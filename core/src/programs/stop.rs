//! Stops programs that were checked, and only exactly those.
//!
//! Only a program with a window can be asked to close. The others get no message, and a console
//! signal also hits everything else in that console.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::{
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

use super::handle::Handle;
use super::look::{owner, seen_windows};
use super::reach::Reach;
use super::shown::Stays;
use super::world::Running;

/// Programs that are held open. Until they are let go, their numbers go to nobody else, so
/// `World::below` still finds what they started after they ended.
pub struct Held(pub(super) Vec<(Running, Handle)>);

impl Held {
    /// All of them or none.
    pub fn open<'a>(
        members: impl Iterator<Item = &'a Running>,
        reach: &Reach,
    ) -> Result<Held, Stays> {
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
        let mut held = Vec::new();
        for program in members {
            let handle = Handle::open(program, rights)?;
            if !reach.holds(&handle) {
                return Err(Stays::Refused);
            }
            // Somebody else can hold an ended program open, so it can still be here.
            if handle.ends_within(0) {
                return Err(Stays::Changed);
            }
            held.push((program.clone(), handle));
        }
        // Parents first: one that still runs could start a stopped child again.
        held.sort_by_key(|(program, _)| program.created);
        Ok(Held(held))
    }

    /// Asks their windows to close, as a click on the X does. After an Edge that was stopped without
    /// that, Windows can keep an entry for each tab in Alt+Tab until Explorer starts again.
    pub fn close(&self) {
        for window in seen_windows().unwrap_or_default() {
            let owner = owner(window);
            if self.0.iter().any(|(program, _)| program.id == owner) {
                // Fails for a window that has just closed. What still runs is stopped anyway.
                // SAFETY: only leaves a message, and the programs are held, so it goes to nobody else.
                _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }
    }

    /// Waits at most this long until all of them are gone.
    pub fn ends_within(&self, time: Duration) -> bool {
        let start = Instant::now();
        self.0.iter().all(|(_, handle)| {
            let left = time.saturating_sub(start.elapsed());
            handle.ends_within(left.as_millis() as u32)
        })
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
