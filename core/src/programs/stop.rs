//! Stops programs that were checked, and only exactly those.
//!
//! There is no gentle way: programs without a window get no message, and a console signal also
//! hits everything else in that console.

use windows::Win32::System::Threading::{
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
};

use super::handle::Handle;
use super::reach::Reach;
use super::world::Running;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotHeld {
    /// One of them has ended.
    Changed,
    /// Windows does not let us look at one of them, or stop it.
    Unchecked,
    /// This build may not stop one of them.
    OutOfReach,
}

/// Programs that are held open. Until they are let go, their numbers go to nobody else, so
/// `World::below` still finds what they started after they ended.
pub struct Held(pub(super) Vec<(Running, Handle)>);

impl Held {
    /// All of them or none.
    pub fn open<'a>(
        members: impl Iterator<Item = &'a Running>,
        reach: &Reach,
    ) -> Result<Held, NotHeld> {
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
        let mut held = Vec::new();
        for program in members {
            let handle = Handle::open(program, rights)?;
            if !reach.holds(&handle) {
                return Err(NotHeld::OutOfReach);
            }
            // Somebody else can hold an ended program open, so it can still be here.
            if handle.ends_within(0) {
                return Err(NotHeld::Changed);
            }
            held.push((program.clone(), handle));
        }
        // Parents first: one that still runs could start a stopped child again.
        held.sort_by_key(|(program, _)| program.created);
        Ok(Held(held))
    }

    /// Does not wait until they are gone.
    pub fn end(&self) {
        for (_, handle) in &self.0 {
            // Fails for one that has just ended by itself. What counts is the look below.
            // SAFETY: the handle is open.
            _ = unsafe { TerminateProcess(handle.raw(), 1) };
        }
    }

    /// What still runs after 5 seconds each.
    pub fn left(&self) -> Vec<&Running> {
        let left = self
            .0
            .iter()
            .filter(|(_, handle)| !handle.ends_within(5000));
        left.map(|(program, _)| program).collect()
    }
}
