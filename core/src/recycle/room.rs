//! Finds out whether the Recycle Bin of a drive can take something. When its limit is reached,
//! Windows deletes the oldest things in it for good, without asking.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
};
use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::core::{Error, HSTRING, PCWSTR, Result};

use super::{NotMoved, wide};

const POLICIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
const VOLUMES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume";

/// What Windows says about the bin of one drive.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Settings {
    /// The drive's bin is switched off, or a policy forbids it.
    pub off: bool,
    pub max_megabytes: Option<u32>,
    /// A policy can lower the limit to a part of the drive.
    pub max_percent: Option<u32>,
    pub drive_bytes: u64,
}

pub(super) fn check(path: &Path, bytes: u64) -> std::result::Result<(), NotMoved> {
    let drive = drive_of(path).ok_or(NotMoved::NoBin)?;
    let settings = read_settings(&drive).map_err(|_| NotMoved::NoBin)?;
    let held = held_bytes(&drive).map_err(|_| NotMoved::NoBin)?;
    decide(settings, held, bytes)
}

pub(super) fn decide(
    settings: Settings,
    held: u64,
    bytes: u64,
) -> std::result::Result<(), NotMoved> {
    if settings.off {
        return Err(NotMoved::NoBin);
    }
    let limit = limit(settings);
    // Windows may count a little more than the scan did.
    let margin = limit / 20;
    let needed = bytes.saturating_add(margin);
    if needed > limit {
        Err(NotMoved::TooBig)
    } else if held.saturating_add(needed) > limit {
        Err(NotMoved::Full)
    } else {
        Ok(())
    }
}

fn limit(settings: Settings) -> u64 {
    let percent = |part: u32| settings.drive_bytes / 100 * u64::from(part);
    let own = match settings.max_megabytes {
        Some(megabytes) => u64::from(megabytes) * 1024 * 1024,
        // Windows writes the limit when it first uses a bin: 10% of the first 40 GB and 5% of the
        // rest. 5% of everything is never more than that.
        None => percent(5),
    };
    settings
        .max_percent
        .map_or(own, |part| own.min(percent(part)))
}

/// `C:\` for a path on drive C, or `None` when another drive is mounted in a folder on the way.
fn drive_of(path: &Path) -> Option<PathBuf> {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return None;
    };
    let drive = format!(r"{}:\", char::from(letter));

    // The prefix allows long paths, and Windows keeps it in the answer.
    let mut long = OsString::from(r"\\?\");
    long.push(path);
    let mut root = vec![0; long.len() + 2];
    // SAFETY: the text ends with a zero, and the buffer outlives the call.
    unsafe { GetVolumePathNameW(PCWSTR(wide(&long).as_ptr()), &mut root) }.ok()?;
    let same = until_zero(&root) == format!(r"\\?\{drive}");
    same.then(|| drive.into())
}

fn read_settings(drive: &Path) -> Result<Settings> {
    let volume = format!(r"{VOLUMES}\{}", volume_guid(drive)?);
    let is_on =
        |place, key: &str, name| Ok::<_, Error>(number(place, key, name)?.unwrap_or(0) != 0);
    let max_percent = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .map(|place| number(place, POLICIES, "RecycleBinSize"))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    Ok(Settings {
        off: is_on(HKEY_CURRENT_USER, &volume, "NukeOnDelete")?
            || is_on(HKEY_CURRENT_USER, POLICIES, "NoRecycleFiles")?
            || is_on(HKEY_LOCAL_MACHINE, POLICIES, "NoRecycleFiles")?,
        max_megabytes: number(HKEY_CURRENT_USER, &volume, "MaxCapacity")?,
        max_percent: max_percent.into_iter().flatten().min(),
        drive_bytes: drive_bytes(drive)?,
    })
}

/// The `{guid}` that Windows files the bin's settings under.
fn volume_guid(drive: &Path) -> Result<String> {
    let mut name = [0; 64];
    // SAFETY: the text ends with a zero, and the buffer outlives the call.
    unsafe { GetVolumeNameForVolumeMountPointW(&HSTRING::from(drive), &mut name) }?;
    let name = until_zero(&name);
    Ok(name
        .trim_start_matches(r"\\?\Volume")
        .trim_end_matches('\\')
        .to_owned())
}

/// A missing value is `None`. One that cannot be read is an error, because it could mean "off".
fn number(place: HKEY, key: &str, name: &str) -> Result<Option<u32>> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` has the four bytes that `size` promises, and both outlive the call.
    let status = unsafe {
        RegGetValueW(
            place,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    match status {
        ERROR_SUCCESS => Ok(Some(value)),
        ERROR_FILE_NOT_FOUND => Ok(None),
        other => Err(other.to_hresult().into()),
    }
}

fn drive_bytes(drive: &Path) -> Result<u64> {
    let mut total = 0;
    // SAFETY: the text ends with a zero, and `total` outlives the call.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(drive), None, Some(&mut total), None) }?;
    Ok(total)
}

/// What this person's bin on this drive holds now.
pub(super) fn held_bytes(drive: &Path) -> Result<u64> {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the text ends with a zero, and `info` says its own size and outlives the call.
    unsafe { SHQueryRecycleBinW(&HSTRING::from(drive), &mut info) }?;
    Ok(info.i64Size.max(0) as u64)
}

fn until_zero(text: &[u16]) -> String {
    let end = text
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}
