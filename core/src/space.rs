//! Where the space went: the places that got the most new files, and the ones that hold the most.
//! Only shown. Nothing here says that something can go.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::ai_apps::Places;
use crate::model::{Hint, Part, Space, Spot};
use crate::walk::tree::{Folder, Id, Tree};

pub const DAYS: u32 = 7;
/// Smaller places do not explain where the space went.
const SMALLEST: u64 = 1 << 30;
const ROWS: usize = 10;
const PARTS: usize = 5;

/// `tree` counted the files of the last `DAYS` days as new.
pub fn space(tree: &Tree, places: &Places) -> Space {
    space_from(tree, places, SMALLEST)
}

fn space_from(tree: &Tree, places: &Places, smallest: u64) -> Space {
    let map = Map::new(tree, places, smallest);
    let total = |own: fn(&Folder) -> u64| tree.folders.iter().map(own).sum();
    Space {
        days: DAYS,
        new_bytes: total(Folder::new_bytes),
        new: map.spots(Folder::new_bytes),
        bytes: total(Folder::bytes),
        biggest: map.spots(Folder::bytes),
    }
}

/// Which folders stand for something that a person knows.
struct Map<'a> {
    tree: &'a Tree,
    smallest: u64,
    /// Always a row of their own, with words about how to make them smaller.
    hinted: HashMap<Id, (String, Hint)>,
    /// Never a row, because everything is in there: the drive, the home folder, and so on.
    open: HashSet<Id>,
    /// Never split: the folder of one app, or one that a person knows as a whole.
    whole: HashSet<Id>,
    /// Where Windows adds a number to the name of each app.
    packages: Option<Id>,
}

impl<'a> Map<'a> {
    fn new(tree: &'a Tree, places: &Places, smallest: u64) -> Map<'a> {
        let home = tree.find(&places.home);
        let below = |path: &str| tree.below(home?, Path::new(path));
        let mut open: HashSet<Id> = home.into_iter().collect();
        open.extend(home.iter().flat_map(|&home| tree.with_ancestors(home)));
        open.extend(below("AppData"));
        let mut whole: HashSet<Id> = tree.find(&places.temp).into_iter().collect();
        for apps in [
            r"AppData\Local",
            r"AppData\LocalLow",
            r"AppData\Roaming",
            r"AppData\Local\Microsoft",
            r"AppData\Roaming\Microsoft",
            r"AppData\Local\Packages",
            r"AppData\Local\Programs",
        ] {
            if let Some(apps) = below(apps) {
                open.insert(apps);
                whole.extend(tree.children(apps));
            }
        }
        let is_known = |name: &str| {
            name.starts_with('.')
                || name.starts_with("OneDrive")
                || ["Desktop", "Downloads", "Music", "Pictures", "Videos"].contains(&name)
        };
        let in_home = home.iter().flat_map(|&home| tree.children(home));
        whole.extend(in_home.filter(|&&id| is_known(&tree.name(id))));

        let linux = places.linux.iter().map(|(name, folder)| {
            let id = tree.find(folder)?;
            Some((id, (name.clone(), Hint::Linux)))
        });
        let docker = below(r"AppData\Local\Docker\wsl");
        let android = below(r"AppData\Local\Android\Sdk\system-images");
        let hinted = linux
            .chain([
                docker.map(|id| (id, ("Docker".into(), Hint::Docker))),
                android.map(|id| (id, ("Android".into(), Hint::Android))),
            ])
            .flatten()
            .collect();
        Map {
            tree,
            smallest,
            hinted,
            open,
            whole,
            packages: below(r"AppData\Local\Packages"),
        }
    }

    /// The biggest places by what `own` says about each folder without the folders in it. No file is
    /// in two of them.
    fn spots(&self, own: fn(&Folder) -> u64) -> Vec<Spot> {
        let mut sums: Vec<u64> = self.tree.folders.iter().map(own).collect();
        let mut rows = Vec::new();
        // A parent always comes before its children.
        for id in (0..sums.len()).rev() {
            if self.hinted.contains_key(&id) && sums[id] >= self.smallest {
                rows.push(id);
            } else if let Some(parent) = self.tree.parent(id) {
                sums[parent] += sums[id];
            }
        }
        let roots = (0..sums.len()).take_while(|&id| self.tree.parent(id).is_none());
        let mut next: Vec<Id> = roots.filter(|&root| self.is_big(root, &sums)).collect();
        while let Some(id) = next.pop() {
            match self.split(id, &sums) {
                Some(parts) => next.extend(parts),
                None => rows.push(id),
            }
        }
        rows.sort_by_key(|&id| (Reverse(sums[id]), id));
        rows.truncate(ROWS);
        rows.into_iter().map(|id| self.spot(id, &sums)).collect()
    }

    /// Big enough for a row, and it has none yet.
    fn is_big(&self, id: Id, sums: &[u64]) -> bool {
        sums[id] >= self.smallest && !self.hinted.contains_key(&id)
    }

    /// The folders that say more than the one around them, as long as one of them holds the half of
    /// it. Many small ones say less: "30 GB in test copies" helps more than the first of 40 copies.
    fn split(&self, id: Id, sums: &[u64]) -> Option<Vec<Id>> {
        let parts = self.tree.children(id).iter().copied();
        let parts: Vec<Id> = parts.filter(|&part| self.is_big(part, sums)).collect();
        let biggest = parts.iter().map(|&part| sums[part]).max().unwrap_or(0);
        let has_main_part = biggest >= sums[id].div_ceil(2);
        let says_more = self.open.contains(&id) || has_main_part && !self.is_whole(id);
        says_more.then_some(parts)
    }

    fn is_whole(&self, id: Id) -> bool {
        let folder = &self.tree.folders[id];
        folder.checkout || folder.package || self.whole.contains(&id)
    }

    /// What explains the most of a place. A folder with hardly more than one folder in it leaves the
    /// word to that one, up to the packages: "app\\build" says more than "app".
    fn parts(&self, id: Id, sums: &[u64]) -> Vec<Part> {
        let mut parts: Vec<Part> = Vec::new();
        // The others have a row of their own.
        let inside = |id| {
            let folders = self.tree.children(id).iter().copied();
            folders.filter(|id| !self.hinted.contains_key(id))
        };
        for child in inside(id) {
            let (mut last, mut name) = (child, PathBuf::from(self.tree.name(child)));
            while !self.tree.folders[last].package
                && let Some(main) = inside(last).max_by_key(|&id| sums[id])
                && sums[main] >= (sums[last] / 4 * 3).max(1)
            {
                last = main;
                name.push(self.tree.name(main));
            }
            if sums[last] >= self.smallest / 10 {
                parts.push(Part {
                    name: name.to_string_lossy().into_owned(),
                    bytes: sums[last],
                });
            }
        }
        parts.sort_by_key(|part| Reverse(part.bytes));
        parts.truncate(PARTS);
        parts
    }

    fn spot(&self, id: Id, sums: &[u64]) -> Spot {
        let hinted = self.hinted.get(&id);
        let name = match hinted {
            Some((name, _)) => name.clone(),
            None => {
                let name = self.tree.name(id);
                let is_package = self.packages.is_some() && self.tree.parent(id) == self.packages;
                match (name.as_str(), name.split_once('_')) {
                    (".t3", _) => "T3 Code".into(),
                    (".claude", _) => "Claude Code".into(),
                    (".codex", _) => "Codex".into(),
                    (_, Some((app, _))) if is_package => app.into(),
                    _ => name,
                }
            }
        };
        Spot {
            name,
            path: self.tree.path(id).to_string_lossy().into_owned(),
            bytes: sums[id],
            parts: match hinted {
                Some(_) => Vec::new(),
                None => self.parts(id, sums),
            },
            hint: hinted.map(|(_, hint)| *hint),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::tests::set_time;
    use crate::walk::drives::real_path;
    use crate::walk::tree::Watch;
    use std::fs;
    use std::time::{Duration, SystemTime};

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    struct Pc {
        _folder: tempfile::TempDir,
        root: PathBuf,
    }

    impl Pc {
        fn new() -> Pc {
            let folder = tempfile::tempdir().unwrap();
            let root = real_path(folder.path()).unwrap();
            Pc {
                _folder: folder,
                root,
            }
        }

        fn file(&self, path: &str, bytes: usize, days: u32) {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![0; bytes]).unwrap();
            set_time(&path, SystemTime::now() - DAY * days);
        }

        fn places(&self) -> Places {
            Places {
                home: self.root.join("Users").join("sam"),
                temp: self.root.join(r"Users\sam\AppData\Local\Temp"),
                ..Places::default()
            }
        }

        fn space(&self, places: &Places) -> Space {
            let watch = Watch {
                new_since: Some(SystemTime::now() - DAY * DAYS),
                ..Watch::default()
            };
            let tree = Tree::walk(std::slice::from_ref(&self.root), &watch);
            space_from(&tree, places, 100)
        }
    }

    fn rows(spots: &[Spot]) -> Vec<(&str, u64)> {
        spots.iter().map(|spot| (&*spot.name, spot.bytes)).collect()
    }

    #[test]
    fn tells_new_files_from_old_ones() {
        let pc = Pc::new();
        pc.file(r"Users\sam\AppData\Local\Temp\a\new", 300, 6);
        pc.file(r"Users\sam\AppData\Local\Temp\b\old", 500, 8);
        pc.file(r"Users\sam\Pictures\trip\old.jpg", 900, 400);
        // Too small for a row, but it counts.
        pc.file(r"Users\sam\Music\new.mp3", 7, 1);
        let space = pc.space(&pc.places());
        assert_eq!((space.days, space.new_bytes, space.bytes), (7, 307, 1707));
        assert_eq!(rows(&space.new), [("Temp", 300)]);
        assert_eq!(rows(&space.biggest), [("Pictures", 900), ("Temp", 800)]);
        assert!(space.new[0].path.ends_with(r"AppData\Local\Temp"));
    }

    #[test]
    fn a_file_that_was_copied_here_is_new_whatever_its_date() {
        let pc = Pc::new();
        let path = pc.root.join("copied");
        fs::write(&path, [0; 200]).unwrap();
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() - DAY * 900).unwrap();
        drop(file);
        assert_eq!(pc.space(&pc.places()).new_bytes, 200);
    }

    #[test]
    fn names_projects_and_apps_and_not_what_is_in_them() {
        let pc = Pc::new();
        pc.file(r"code\work\app\.git\HEAD", 1, 1);
        pc.file(r"code\work\app\target\debug\big", 400, 1);
        pc.file(r"code\work\site\.git\HEAD", 1, 1);
        pc.file(r"code\work\site\src\big", 200, 1);
        pc.file(r"Users\sam\.t3\worktrees\app\copy\big", 300, 1);
        pc.file(r"Users\sam\AppData\Roaming\Code\User\big", 150, 1);
        pc.file(
            r"Users\sam\AppData\Local\Packages\Claude_pzs8sxr\Local\big",
            120,
            1,
        );
        let space = pc.space(&pc.places());
        let expected = [
            ("app", 401),
            ("T3 Code", 300),
            ("site", 201),
            ("Code", 150),
            ("Claude", 120),
        ];
        assert_eq!(rows(&space.new), expected);
        assert_eq!(rows(&space.biggest), expected);
    }

    #[test]
    fn many_small_folders_stay_one_place() {
        let pc = Pc::new();
        for copy in 0..12 {
            pc.file(&format!(r"code\test-copies\{copy}\.git\HEAD"), 1, 1);
            pc.file(&format!(r"code\test-copies\{copy}\big"), 110, 1);
        }
        pc.file(r"code\one\big", 500, 1);
        let space = pc.space(&pc.places());
        assert_eq!(rows(&space.new), [("test-copies", 12 * 111), ("one", 500)]);
    }

    #[test]
    fn a_git_folder_around_everything_is_no_project() {
        let pc = Pc::new();
        pc.file(r"Users\sam\.git\HEAD", 1, 1);
        pc.file(r"Users\sam\code\app\big", 200, 1);
        assert_eq!(rows(&pc.space(&pc.places()).new), [("app", 200)]);
    }

    #[test]
    fn big_disks_count_apart_and_say_how_to_make_them_smaller() {
        let pc = Pc::new();
        let local = r"Users\sam\AppData\Local";
        pc.file(
            &format!(r"{local}\Docker\wsl\disk\docker_data.vhdx"),
            500,
            90,
        );
        pc.file(&format!(r"{local}\Docker\log\big"), 130, 90);
        pc.file(&format!(r"{local}\wsl\{{id}}\ext4.vhdx"), 400, 90);
        pc.file(
            &format!(r"{local}\Android\Sdk\system-images\android-36\big"),
            300,
            90,
        );
        pc.file(&format!(r"{local}\Android\Sdk\ndk\big"), 50, 90);
        let places = Places {
            linux: vec![
                ("Ubuntu".into(), pc.root.join(local).join(r"wsl\{id}")),
                ("Gone".into(), pc.root.join("gone")),
            ],
            ..pc.places()
        };
        let space = pc.space(&places);
        assert!(space.new.is_empty());
        let seen: Vec<_> = space
            .biggest
            .iter()
            .map(|spot| (&*spot.name, spot.bytes, spot.hint))
            .collect();
        assert_eq!(
            seen,
            [
                ("Docker", 500, Some(Hint::Docker)),
                ("Ubuntu", 400, Some(Hint::Linux)),
                ("Android", 300, Some(Hint::Android)),
                // The rest of Docker's folder, without its disk.
                ("Docker", 130, None),
            ]
        );
    }

    #[test]
    fn a_big_disk_is_never_a_part_of_the_folder_around_it() {
        let pc = Pc::new();
        let sdk = r"Users\sam\AppData\Local\Android\Sdk";
        pc.file(&format!(r"{sdk}\system-images\android-36\big"), 900, 90);
        pc.file(&format!(r"{sdk}\ndk\big"), 200, 90);
        let space = pc.space(&pc.places());
        assert_eq!(rows(&space.biggest), [("Android", 900), ("Android", 200)]);
        let parts = space.biggest[1].parts.iter();
        let parts: Vec<_> = parts.map(|part| (&*part.name, part.bytes)).collect();
        assert_eq!(parts, [(r"Sdk\ndk", 200)]);
    }

    #[test]
    fn a_linux_that_has_a_whole_drive_is_one_place() {
        let pc = Pc::new();
        pc.file("ext4.vhdx", 500, 90);
        let places = Places {
            linux: vec![("Ubuntu".into(), pc.root.clone())],
            ..pc.places()
        };
        assert_eq!(rows(&pc.space(&places).biggest), [("Ubuntu", 500)]);
    }

    #[test]
    fn a_place_tells_what_is_biggest_in_it() {
        let pc = Pc::new();
        pc.file(r"code\app\.git\HEAD", 1, 1);
        pc.file(r"code\app\package.json", 1, 1);
        pc.file(r"code\app\node_modules\one\deep\big", 300, 1);
        pc.file(r"code\app\packages\web\dist\js\big", 150, 1);
        pc.file(r"code\app\packages\web\readme", 10, 1);
        pc.file(r"code\app\src\small", 9, 1);
        pc.file(r"code\app\old\big", 800, 90);
        let space = pc.space(&pc.places());
        let parts = |spot: &Spot| {
            let parts = spot.parts.iter();
            let parts = parts.map(|part| (part.name.clone(), part.bytes));
            parts.collect::<Vec<_>>()
        };
        let packages = ("node_modules".to_string(), 300);
        let built = (r"packages\web\dist\js".to_string(), 150);
        assert_eq!(parts(&space.new[0]), [packages.clone(), built.clone()]);
        let old = ("old".to_string(), 800);
        assert_eq!(parts(&space.biggest[0]), [old, packages, built]);
    }

    #[test]
    fn shows_ten_at_most() {
        let pc = Pc::new();
        for app in 1..=14 {
            pc.file(&format!(r"Users\sam\.app{app}\big"), 100 + app, 1);
        }
        let space = pc.space(&pc.places());
        assert_eq!(space.new.len(), 10);
        assert_eq!((space.new[0].bytes, space.new[9].bytes), (114, 105));
    }
}
