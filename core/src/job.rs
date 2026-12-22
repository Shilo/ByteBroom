//! Windows jobs. What a program in a job starts is in the job by birth, and no id, name, or
//! folder can be mistaken for it.

use std::ffi::c_void;
use std::io::{self, ErrorKind};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, OpenJobObjectW,
    SetInformationJobObject,
};
use windows::core::{HSTRING, PCWSTR};

pub struct Job(OwnedHandle);

impl Job {
    /// Everything in it ends when nobody holds the job any more, also if ByteBroom crashes. Fails
    /// if there is one with this name: that one can hold other programs.
    pub fn create(name: Option<&HSTRING>) -> io::Result<Job> {
        let name = name.map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr()));
        // SAFETY: a name ends with a zero, and nothing runs between the two calls.
        let (job, is_old) = unsafe {
            let job = CreateJobObjectW(None, name)?;
            (job, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        // SAFETY: the handle is new, and nobody else closes it.
        let job = Job(unsafe { OwnedHandle::from_raw_handle(job.0) });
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

    /// Finds the job that somebody else made, only to ask who is in it. Do not keep it: its
    /// programs run on until this is closed too.
    pub fn open(name: &HSTRING) -> io::Result<Job> {
        const JOB_OBJECT_QUERY: u32 = 4;
        // SAFETY: the name ends with a zero.
        let job = unsafe { OpenJobObjectW(JOB_OBJECT_QUERY, false, name) }?;
        // SAFETY: the handle is new, and nobody else closes it.
        Ok(Job(unsafe { OwnedHandle::from_raw_handle(job.0) }))
    }

    /// Everything that the program starts from now on is in the job too.
    pub fn add(&self, program: &Child) -> io::Result<()> {
        // SAFETY: both handles are open.
        unsafe { AssignProcessToJobObject(self.raw(), HANDLE(program.as_raw_handle())) }?;
        Ok(())
    }

    pub fn raw(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }
}
