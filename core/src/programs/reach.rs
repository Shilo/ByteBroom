//! Which programs may be stopped at all. A mistake in a rule must not cost a developer the
//! programs on their own PC, so a development build can only stop what a test or
//! `examples/leftovers.rs` started.
//!
//! Such programs are in a Windows job.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::Path;
use std::process::Child;

use windows::Win32::System::JobObjects::IsProcessInJob;
use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;
use windows::core::HSTRING;

use super::handle::Handle;
use super::world::Running;
use crate::job::Job;

pub enum Reach {
    Only(OnlyJob),
    /// Only the finished app has this. Tests and development builds cannot even name it.
    #[cfg(not(debug_assertions))]
    WholePc,
}

impl Reach {
    /// False also if the program has ended.
    pub(super) fn includes(&self, program: &Running) -> bool {
        let handle = Handle::open(program, PROCESS_QUERY_LIMITED_INFORMATION);
        handle.is_ok_and(|handle| self.holds(&handle))
    }

    pub(super) fn holds(&self, program: &Handle) -> bool {
        match self {
            Reach::Only(job) => job.holds(program),
            #[cfg(not(debug_assertions))]
            Reach::WholePc => true,
        }
    }
}

/// A real job. There is no empty one on purpose: for Windows "no job" means "any job", and most
/// programs are in one.
pub struct OnlyJob(Job);

impl OnlyJob {
    /// Makes the job for this folder. Everything in it ends when nobody holds the job any more,
    /// also if the caller crashes. Fails if the folder has one: that one can hold other programs.
    pub fn create(folder: &Path) -> io::Result<OnlyJob> {
        Ok(OnlyJob(Job::create(Some(&name(folder)?))?))
    }

    /// Finds the job that somebody else made for this folder, only to ask who is in it. Do not
    /// keep it: its programs run on until this is closed too.
    pub fn open(folder: &Path) -> io::Result<OnlyJob> {
        Ok(OnlyJob(Job::open(&name(folder)?)?))
    }

    /// Everything that the program starts from now on is in the job too.
    pub fn add(&self, program: &Child) -> io::Result<()> {
        self.0.add(program)
    }

    fn holds(&self, program: &Handle) -> bool {
        let mut inside = false.into();
        // SAFETY: both handles are open, and the pointer outlives the call.
        let asked = unsafe { IsProcessInJob(program.raw(), Some(self.0.raw()), &mut inside) };
        asked.is_ok() && inside.as_bool()
    }
}

/// Fails if the folder does not exist.
fn name(folder: &Path) -> io::Result<HSTRING> {
    let mut hash = DefaultHasher::new();
    fs::canonicalize(folder)?.hash(&mut hash);
    Ok(format!(r"Local\ByteBroom-only-{:016x}", hash.finish()).into())
}
