//! Asks the Windows shell to recycle a file or a folder.
//!
//! `RecycleItem` only recycles. `IFileOperation`, the usual way, deletes for good when it cannot
//! recycle, and no flag makes it fail instead.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{E_FAIL, PROPERTYKEY};
use windows::Win32::Storage::EnhancedStorage::PKEY_FileName;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    BHID_Transfer, COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
    COPYENGINE_E_SHARING_VIOLATION_DEST, COPYENGINE_E_SHARING_VIOLATION_SRC,
    FOLDERID_RecycleBinFolder, IShellItem, IShellItem2, ITransferSource, KF_FLAG_DEFAULT,
    PID_DISPLACED_FROM, PSGUID_DISPLACED, SHCreateItemFromParsingName,
    SHCreateItemFromRelativeName, SHGetKnownFolderItem, SIGDN_FILESYSPATH, TSF_NORMAL,
};
use windows::core::{Error, HSTRING, PWSTR, Result};

use super::{NotMoved, held};

pub(super) fn recycle(path: &Path) -> std::result::Result<(), NotMoved> {
    match in_apartment(|| recycle_and_look(path)) {
        Ok(true) => Ok(()),
        Ok(false) => Err(NotMoved::Failed),
        Err(error) => Err(reason(&error)),
    }
}

fn reason(error: &Error) -> NotMoved {
    match error.code() {
        COPYENGINE_E_RECYCLE_SIZE_TOO_BIG => NotMoved::TooBig,
        // Which one Windows picks depends on how the other program opened the file.
        COPYENGINE_E_SHARING_VIOLATION_SRC
        | COPYENGINE_E_SHARING_VIOLATION_DEST
        | COPYENGINE_E_ACCESS_DENIED_SRC => NotMoved::InUse,
        _ => NotMoved::Failed,
    }
}

/// Moves it, then looks in the bin whether it can go back to its old place from there.
fn recycle_and_look(path: &Path) -> Result<bool> {
    let bin = bin()?;
    let is_folder = path.is_dir();
    // SAFETY: the text ends with a zero, and all objects outlive the calls that use them.
    let place = unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let source: ITransferSource = item.GetParent()?.BindToHandler(None, &BHID_Transfer)?;
        let moved = source.RecycleItem(&item, &bin, TSF_NORMAL.0 as u32)?;
        PathBuf::from(text(moved.GetDisplayName(SIGDN_FILESYSPATH)?))
    };
    let from = match held::came_from(&place) {
        Some(from) => from,
        // A note that is written in a new way. The shell knows it, but can leave out the end of a
        // file name, depending on a setting of Explorer.
        None => {
            // SAFETY: the text ends with a zero, and `bin` outlives the call.
            original_path(&unsafe {
                SHCreateItemFromRelativeName(&bin, &HSTRING::from(place.as_path()), None)
            }?)?
        }
    };
    let is_there = if is_folder {
        place.is_dir()
    } else {
        place.is_file()
    };
    Ok(is_there && from == path)
}

pub(super) fn bin() -> Result<IShellItem> {
    // SAFETY: the id outlives the call.
    unsafe { SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) }
}

/// Where Explorer would put an entry of the bin back.
pub(super) fn original_path(entry: &IShellItem2) -> Result<PathBuf> {
    const FROM: PROPERTYKEY = PROPERTYKEY {
        fmtid: PSGUID_DISPLACED,
        pid: PID_DISPLACED_FROM,
    };
    // SAFETY: the keys outlive the calls, and `text` takes over each answer.
    let (parent, name) = unsafe {
        (
            text(entry.GetString(&FROM)?),
            text(entry.GetString(&PKEY_FileName)?),
        )
    };
    let path = PathBuf::from(parent).join(name);
    // The bin writes long paths with this prefix. Explorer restores them all the same.
    let short = path.to_str().and_then(|path| path.strip_prefix(r"\\?\"));
    Ok(short.map_or_else(|| path.clone(), PathBuf::from))
}

/// Copies a text the shell allocated and frees it.
///
/// # Safety
/// `from` comes from the shell, and nobody else uses or frees it.
pub(crate) unsafe fn text(from: PWSTR) -> OsString {
    // SAFETY: the shell's texts end with a zero. The caller promises the rest.
    unsafe {
        let copy = OsString::from_wide(from.as_wide());
        CoTaskMemFree(Some(from.0.cast()));
        copy
    }
}

/// Runs `work` on a thread of its own, because the calling thread may already have set up COM in
/// a way that does not suit the shell.
pub(super) fn in_apartment<T: Send>(work: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    let run = || {
        // SAFETY: a fresh thread, and every success is paired with one `CoUninitialize`.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;
        let result = work();
        // SAFETY: `work` has returned, so its COM objects are gone.
        unsafe { CoUninitialize() };
        result
    };
    std::thread::scope(|scope| scope.spawn(run).join()).unwrap_or_else(|_| Err(E_FAIL.into()))
}
