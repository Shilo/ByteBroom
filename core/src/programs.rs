//! Programs that AI apps started and left running: finds them, and stops what a person chose.
//! `Look::stop` is the only part that changes anything.
//!
//! Command lines and environments can hold secrets. They are read to decide, and never logged,
//! stored, or shown.

mod apps;
mod buffer;
mod chats;
mod details;
mod handle;
mod judge;
mod look;
pub mod reach;
pub mod shown;
mod stop;
#[cfg(test)]
mod tests;
pub mod world;

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use crate::ai_apps::{self, Places};
use chats::Chats;
use details::details;
pub(crate) use details::own_id;
use judge::{Case, Family, families, started};
use reach::Reach;
use shown::{Row, Shown, Stays, Stopped, What};
use stop::Held;
use world::{Running, World};

/// Long enough to see that a program does something.
const WATCH: Duration = Duration::from_secs(1);
/// Longer, because this is the last look before a program is stopped.
const LAST_WATCH: Duration = Duration::from_secs(2);
/// For a browser to close its window by itself. Longer means that it asks something, and nobody
/// has to answer: the person was told that what is not saved is lost.
const CLOSING: Duration = Duration::from_secs(3);

/// What was found. The programs are looked at again before one of them is stopped.
pub struct Look {
    world: World,
    at: Instant,
    rows: Vec<(Row, Vec<Family>)>,
}

/// Takes a second. `only` leaves out what is not in reach. `None` if Windows does not answer.
pub fn look(places: &Places, only: Option<&Reach>) -> Option<Look> {
    let before = World::now()?;
    let at = Instant::now();
    sleep(WATCH);
    let world = World::now()?;
    let mut families = judge(&[(&before, at.elapsed())], &world, places);
    if let Some(reach) = only {
        families.retain(|family| reach.includes(family.top()));
    }
    Some(Look {
        rows: rows(families, places),
        world,
        at: Instant::now(),
    })
}

impl Look {
    pub fn shown(&self) -> Shown {
        Shown {
            rows: self.rows.iter().map(|(row, _)| row.clone()).collect(),
            apps: apps::apps(&self.world),
        }
    }

    /// Watches everything once more, and stops what may still be stopped of these rows.
    pub fn stop(&self, ids: &[u32], places: &Places, reach: &Reach) -> Vec<Stopped> {
        let (before, at) = (World::now(), Instant::now());
        sleep(LAST_WATCH);
        let now = before.zip(World::now()).map(|(before, now)| {
            let earlier = [(&self.world, self.at.elapsed()), (&before, at.elapsed())];
            judge(&earlier, &now, places)
        });
        let chosen = self.rows.iter().filter(|(row, _)| ids.contains(&row.id));
        let held: Vec<(u32, Vec<Result<Ready, Stays>>)> = chosen
            .map(|(row, families)| {
                let hold = |family: &Family| match family.stays {
                    None => Ready::hold(family, now.as_deref(), reach),
                    // Nobody agreed to stop it.
                    Some(stays) => Err(stays),
                };
                (row.id, families.iter().map(hold).collect())
            })
            .collect();
        // Waits for none of them before all are told to end, so the check above does not get old.
        let ready = || held.iter().flat_map(|(_, ready)| ready).flatten();
        for ready in ready() {
            if ready.has_window {
                ready.held.close();
            } else {
                ready.held.end();
            }
        }
        let start = Instant::now();
        for ready in ready().filter(|ready| ready.has_window) {
            let left = CLOSING.saturating_sub(start.elapsed());
            if !ready.held.ends_within(left) {
                ready.held.end();
            }
        }
        let freed = |ready: Result<Ready, Stays>| ready?.freed();
        held.into_iter()
            .map(|(id, ready)| sum(id, ready.into_iter().map(freed).collect()))
            .collect()
    }
}

fn judge(earlier: &[(&World, Duration)], now: &World, places: &Places) -> Vec<Family> {
    families(&Case {
        earlier,
        now,
        chats: &Chats::read(&places.home, now),
        places,
        time: SystemTime::now(),
        read: &|program| details(program, &judge::VARIABLES),
    })
}

/// The same family in a new look, if it may still be stopped.
fn again<'a>(seen: &Family, now: Option<&'a [Family]>) -> Result<&'a Family, Stays> {
    let mut now = now.ok_or(Stays::Unchecked)?.iter();
    let same = now
        // A shell can start another program meanwhile.
        .find(|family| family.top().is(seen.top()) && family.main().is(seen.main()))
        .ok_or(Stays::Changed)?;
    // A server that starts something is in use again. A browser does that by itself.
    let was_seen = |program: &Running| seen.members.iter().any(|one| one.is(program));
    let mut members = same.members.iter().filter(ends_only_if_told);
    if same.what == What::Server && !members.all(was_seen) {
        return Err(Stays::Changed);
    }
    if same.look_first && !seen.look_first {
        return Err(Stays::Window);
    }
    same.stays.map_or(Ok(same), Err)
}

/// A family that may be stopped.
struct Ready {
    members: Vec<Running>,
    held: Held,
    has_window: bool,
}

impl Ready {
    fn hold(seen: &Family, now: Option<&[Family]>, reach: &Reach) -> Result<Ready, Stays> {
        let same = again(seen, now)?;
        let members = same.members.clone();
        let held = Held::open(members.iter().filter(ends_only_if_told), reach)?;
        Ok(Ready {
            members,
            held,
            has_window: same.look_first,
        })
    }

    /// Waits until all of it is gone, and returns the memory that it held.
    fn freed(self) -> Result<u64, Stays> {
        if !self.held.left().is_empty() {
            return Err(Stays::Refused);
        }
        // One of them could have started something in the last moment. Parts of a browser end by
        // themselves then.
        for _ in 0..20 {
            let after = World::now().ok_or(Stays::Refused)?;
            let is_left = |member| after.below(member).iter().any(ends_only_if_told);
            if !self.members.iter().any(is_left) {
                return Ok(self.members.iter().map(|member| member.memory).sum());
            }
            sleep(Duration::from_millis(100));
        }
        Err(Stays::Refused)
    }
}

/// `conhost.exe` belongs to Windows and ends with the program that it serves.
fn ends_only_if_told(program: &&Running) -> bool {
    program.name != "conhost.exe"
}

fn sum(id: u32, results: Vec<Result<u64, Stays>>) -> Stopped {
    let gone = results.iter().filter_map(|result| result.ok());
    Stopped {
        id,
        count: gone.clone().count() as u32,
        memory: gone.sum(),
        stays: results.iter().find_map(|result| result.err()),
    }
}

/// Test browsers of one project become one row. There can be dozens of them, all alike.
fn rows(families: Vec<Family>, places: &Places) -> Vec<(Row, Vec<Family>)> {
    // Goes on in the next look, so a number from an old list never means another program.
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let mut rows: Vec<(Row, Vec<Family>)> = Vec::new();
    for family in families {
        let row = row(&family, places);
        let like = |other: &Row| {
            let key = |row: &Row| {
                let project = row.project.clone();
                (row.what, row.app, project, row.look_first, row.stays)
            };
            row.what == What::Browser && key(other) == key(&row)
        };
        match rows.iter_mut().find(|(other, _)| like(other)) {
            Some((same, families)) => {
                same.count += 1;
                same.memory += row.memory;
                same.started = same.started.min(row.started);
                same.chat_used = same.chat_used.max(row.chat_used);
                families.push(family);
            }
            None => {
                let id = NEXT.fetch_add(1, Relaxed);
                rows.push((Row { id, ..row }, vec![family]));
            }
        }
    }
    rows.sort_by_key(|(row, _)| std::cmp::Reverse(row.memory));
    rows
}

fn row(family: &Family, places: &Places) -> Row {
    let home = ai_apps::real(&places.home);
    let project = |folder| ai_apps::project_of(&home, &ai_apps::real(folder)).0;
    let ports = match family.what {
        // Nobody can look at a browser there.
        What::Browser => Vec::new(),
        What::Server => family.ports.clone(),
    };
    Row {
        id: 0,
        what: family.what,
        count: 1,
        app: family.app,
        project: family.folder.as_deref().map(project),
        runs: family.runs.clone(),
        ports,
        memory: family.members.iter().map(|member| member.memory).sum(),
        started: started(family.main()).unwrap_or_default(),
        chat_used: family.used,
        look_first: family.look_first,
        stays: family.stays,
    }
}
