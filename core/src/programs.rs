//! Programs that AI apps started and left running: finds them, and stops what a person chose.
//! `Look::stop` is the only part that changes anything.
//!
//! Command lines and environments can hold secrets. They are read to decide, and never logged,
//! stored, or shown.

mod apps;
mod buffer;
mod chats;
pub mod details;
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
use judge::{Case, Family, families, started};
use reach::Reach;
use shown::{Row, Shown, Stays, Stopped, What};
use stop::{Held, NotHeld};
use world::{Running, World};

/// Long enough to see that a program does something.
const WATCH: Duration = Duration::from_secs(1);
/// Longer, because this is the last look before a program is stopped.
const LAST_WATCH: Duration = Duration::from_secs(2);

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
    let mut families = judge(&before, &world, at.elapsed(), places);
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

    /// Stops what may still be stopped of these rows. Everything is checked twice more: before the
    /// programs are held open, and after they were watched.
    pub fn stop(&self, ids: &[u32], places: &Places, reach: &Reach) -> Vec<Stopped> {
        let chosen = self.rows.iter().filter(|(row, _)| ids.contains(&row.id));
        let first = World::now();
        let since = self.at.elapsed();
        let now = first
            .as_ref()
            .map(|now| judge(&self.world, now, since, places));
        let held: Vec<(u32, Vec<Result<Ready, Stays>>)> = chosen
            .map(|(row, families)| {
                let hold = |family: &Family| Ready::hold(family.top(), now.as_deref(), reach);
                (row.id, families.iter().map(hold).collect())
            })
            .collect();

        let watched = Instant::now();
        sleep(LAST_WATCH);
        let last = first.zip(World::now());
        let now = last.map(|(first, last)| judge(&first, &last, watched.elapsed(), places));
        let end = |ready: Vec<Result<Ready, Stays>>| {
            let results = ready.into_iter().map(|ready| ready?.end(now.as_deref()));
            results.collect::<Vec<_>>()
        };
        held.into_iter()
            .map(|(id, ready)| sum(id, end(ready)))
            .collect()
    }
}

fn judge(before: &World, now: &World, between: Duration, places: &Places) -> Vec<Family> {
    families(&Case {
        before,
        now,
        between,
        chats: &Chats::read(&places.home, now),
        places,
        time: SystemTime::now(),
        read: &|program| details(program, &judge::VARIABLES),
    })
}

/// The family of this program in a new look, if it may still be stopped.
fn again<'a>(top: &Running, now: Option<&'a [Family]>) -> Result<&'a Family, Stays> {
    let mut now = now.ok_or(Stays::Unchecked)?.iter();
    let same = now
        .find(|family| family.top().is(top))
        .ok_or(Stays::Changed)?;
    same.stays.map_or(Ok(same), Err)
}

/// A family that is held open, so that no other program can take the place of one of them.
struct Ready {
    members: Vec<Running>,
    held: Held,
}

impl Ready {
    fn hold(top: &Running, now: Option<&[Family]>, reach: &Reach) -> Result<Ready, Stays> {
        let members = again(top, now)?.members.clone();
        // That one belongs to Windows and ends by itself.
        let programs = members.iter().filter(|member| member.name != "conhost.exe");
        let read = |program: &Running| Some((program.clone(), details(program, &[])?));
        let programs: Option<Vec<_>> = programs.map(read).collect();
        let held = Held::open(&programs.ok_or(Stays::Unchecked)?, reach)?;
        Ok(Ready { members, held })
    }

    /// Returns the memory that is free now.
    fn end(self, now: Option<&[Family]>) -> Result<u64, Stays> {
        let now = &again(&self.members[0], now)?.members;
        let known = |member: &Running| self.members.iter().any(|known| known.is(member));
        if now.len() != self.members.len() || !now.iter().all(known) {
            return Err(Stays::Changed);
        }
        let left = self.held.end();
        let after = World::now().ok_or(Stays::Unchecked)?;
        // One of them could have started something in the last moment.
        let is_late = |program: &&Running| program.name != "conhost.exe" && !known(program);
        let late = |member| after.below(member).iter().any(is_late);
        if left.is_empty() && !self.members.iter().any(late) {
            Ok(now.iter().map(|member| member.memory).sum())
        } else {
            Err(Stays::Refused)
        }
    }
}

impl From<NotHeld> for Stays {
    fn from(reason: NotHeld) -> Stays {
        match reason {
            NotHeld::Changed => Stays::Changed,
            NotHeld::Unchecked => Stays::Unchecked,
            NotHeld::OutOfReach => Stays::Refused,
        }
    }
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
            let key = |row: &Row| (row.what, row.app, row.project.clone(), row.stays);
            row.what == What::Browser && key(other) == key(&row)
        };
        match rows.iter_mut().find(|(other, _)| like(other)) {
            Some((same, families)) => {
                same.count += 1;
                same.memory += row.memory;
                same.started = same.started.min(row.started);
                same.chat_used = same.chat_used.max(row.chat_used);
                same.chat_open |= row.chat_open;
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
        started: started(family.top()).unwrap_or_default(),
        chat_used: family.last.map(|last| last.used),
        chat_open: family.last.is_some_and(|last| last.open),
        stays: family.stays,
    }
}
