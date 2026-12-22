//! Which programs may be stopped at all. A mistake in a rule must not cost a developer the
//! programs on their own PC, so a development build can only stop what a test or
//! `examples/leftovers.rs` started.
//!
//! Such programs are in a Windows job. Windows keeps the membership, children get it by birth,
//! and no id, name, or folder can be mistaken for it.

use std::ffi::c_void;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::process::Child;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, OpenJobObjectW,
    SetInformationJobObject,
};
use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;
use windows::core::HSTRING;

use super::handle::Handle;
use super::world::Running;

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
pub struct OnlyJob(OwnedHandle);

impl OnlyJob {
    /// Makes the job for this folder. Everything in it ends when nobody holds the job any more,
    /// also if the caller crashes. Fails if the folder has one: that one can hold other programs.
    pub fn create(folder: &Path) -> io::Result<OnlyJob> {
        let name = name(folder)?;
        // SAFETY: the name ends with a zero, and nothing runs between the two calls.
        let (job, is_old) = unsafe {
            let job = CreateJobObjectW(None, &name)?;
            (job, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        // SAFETY: the handle is new, and nobody else closes it.
        let job = OnlyJob(unsafe { OwnedHandle::from_raw_handle(job.0) });
        if is_old {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let (from, size) = (&raw const limits, size_of_val(&limits) as u32);
        let kind = JobObjectExtendedLimitInformation;
        // SAFETY: `from` points to `size` bytes that outlive the call.
        unsafe { SetInformationJobObject(job.raw(), kind, from.cast::<c_void>(), size) }?;
        Ok(job)
    }

    /// Finds the job that somebody else made for this folder, only to ask who is in it. Do not
    /// keep it: its programs run on until this is closed too.
    pub fn open(folder: &Path) -> io::Result<OnlyJob> {
        const JOB_OBJECT_QUERY: u32 = 4;
        // SAFETY: the name ends with a zero.
        let job = unsafe { OpenJobObjectW(JOB_OBJECT_QUERY, false, &name(folder)?) }?;
        // SAFETY: the handle is new, and nobody else closes it.
        Ok(OnlyJob(unsafe { OwnedHandle::from_raw_handle(job.0) }))
    }

    /// Everything that the program starts from now on is in the job too.
    pub fn add(&self, program: &Child) -> io::Result<()> {
        // SAFETY: both handles are open.
        unsafe { AssignProcessToJobObject(self.raw(), HANDLE(program.as_raw_handle())) }?;
        Ok(())
    }

    fn holds(&self, program: &Handle) -> bool {
        let mut inside = false.into();
        // SAFETY: both handles are open, and the pointer outlives the call.
        let asked = unsafe { IsProcessInJob(program.raw(), Some(self.raw()), &mut inside) };
        asked.is_ok() && inside.as_bool()
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }
}

/// Fails if the folder does not exist.
fn name(folder: &Path) -> io::Result<HSTRING> {
    let mut hash = DefaultHasher::new();
    fs::canonicalize(folder)?.hash(&mut hash);
    Ok(format!(r"Local\ByteBroom-only-{:016x}", hash.finish()).into())
}
