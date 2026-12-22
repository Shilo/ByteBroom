//! A program that is held open. Until it is let go, Windows gives its id to nobody else.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;

use windows::Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS};
use windows::Win32::Foundation::{
    ERROR_INVALID_PARAMETER, FILETIME, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::Shell::CommandLineToArgvW;
use windows::core::{PCWSTR, PWSTR};

use super::buffer::Buffer;
use super::stop::NotHeld;
use super::world::Running;

pub(super) struct Handle(OwnedHandle);

impl Handle {
    /// Only the program that was seen: its id can have gone to another one since then.
    pub fn open(program: &Running, rights: PROCESS_ACCESS_RIGHTS) -> Result<Handle, NotHeld> {
        // SAFETY: takes only numbers, and `Handle` closes what it returns.
        let opened = unsafe { OpenProcess(rights, false, program.id) };
        let handle = opened.map_err(|error| match error.code() {
            code if code == ERROR_INVALID_PARAMETER.to_hresult() => NotHeld::Changed,
            _ => NotHeld::Unchecked,
        })?;
        // SAFETY: the handle is new, and nobody else closes it.
        let handle = Handle(unsafe { OwnedHandle::from_raw_handle(handle.0) });
        match handle.created() {
            Some(created) if created == program.created => Ok(handle),
            Some(_) => Err(NotHeld::Changed),
            None => Err(NotHeld::Unchecked),
        }
    }

    pub fn raw(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }

    fn created(&self) -> Option<u64> {
        let mut created = FILETIME::default();
        let mut ignored = [FILETIME::default(); 3];
        let [ended, kernel, user] = &mut ignored;
        // SAFETY: all pointers outlive the call.
        unsafe { GetProcessTimes(self.raw(), &mut created, ended, kernel, user) }.ok()?;
        Some(u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
    }

    /// Waits at most this long for its end. Needs the right to wait.
    pub fn ends_within(&self, milliseconds: u32) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.raw(), milliseconds) == WAIT_OBJECT_0 }
    }

    pub fn path(&self) -> Option<PathBuf> {
        // The longest path Windows knows.
        let mut path = vec![0; 32_768];
        let mut length = path.len() as u32;
        let to = PWSTR(path.as_mut_ptr());
        // SAFETY: `path` has room for `length` units.
        unsafe { QueryFullProcessImageNameW(self.raw(), PROCESS_NAME_WIN32, to, &mut length) }
            .ok()?;
        Some(OsString::from_wide(path.get(..length as usize)?).into())
    }

    /// Split the way Windows does it. The first one is the program, as whoever started it wrote it.
    pub fn arguments(&self) -> Option<Vec<String>> {
        let mut line = self.command_line()?;
        // Windows would answer with ByteBroom's own path, or leave out the rest.
        if line.is_empty() || line.contains(&0) {
            return None;
        }
        line.push(0);
        let mut count = 0;
        // SAFETY: the line ends with a zero.
        let list = unsafe { CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut count) };
        if list.is_null() {
            return None;
        }
        let arguments = (0..count as usize)
            // SAFETY: the list has `count` texts, each of them ends with a zero.
            .map(|place| unsafe { (*list.add(place)).to_string() }.ok())
            .collect();
        // SAFETY: Windows made the list for this call, and nothing uses it any more.
        unsafe { LocalFree(Some(HLOCAL(list.cast()))) };
        arguments
    }

    /// Not documented by Microsoft, but needs no right to read the memory of the program.
    fn command_line(&self) -> Option<Vec<u16>> {
        const COMMAND_LINE: PROCESSINFOCLASS = PROCESSINFOCLASS(60);
        // Room for the longest `UNICODE_STRING`.
        let mut answer = Buffer::new((1 << 16) + 64);
        self.ask(COMMAND_LINE, &mut answer)?;
        answer.text(0)
    }

    pub fn ask(&self, what: PROCESSINFOCLASS, answer: &mut Buffer) -> Option<()> {
        let size = answer.size() as u32;
        let (to, length): (*mut c_void, _) = (answer.start(), &mut 0);
        // SAFETY: `to` has room for `size` bytes.
        unsafe { NtQueryInformationProcess(self.raw(), what, to, size, length) }
            .is_ok()
            .then_some(())
    }
}
