//! Reads texts that Windows and its parts keep in the registry. Never writes there.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, KEY_READ, REG_ROUTINE_FLAGS, RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ, RegCloseKey,
    RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{Error, HSTRING, PWSTR, Result};

/// A missing value is `None`.
pub fn text(place: HKEY, key: &str, name: &str) -> Result<Option<String>> {
    let found = value(place, key, name, RRF_RT_REG_SZ)?;
    Ok(found.map(|text| String::from_utf16_lossy(&text).replace('\0', "")))
}

/// A value that holds many texts. Empty ones count, because some values are pairs.
pub fn texts(place: HKEY, key: &str, name: &str) -> Result<Vec<String>> {
    let found = value(place, key, name, RRF_RT_REG_MULTI_SZ)?.unwrap_or_default();
    let texts = found.split(|unit| *unit == 0);
    Ok(texts.map(String::from_utf16_lossy).collect())
}

fn value(place: HKEY, key: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Result<Option<Vec<u16>>> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut bytes = 0;
    // SAFETY: only asks for the size, and all texts outlive the call.
    let status = unsafe { RegGetValueW(place, &key, &name, kind, None, None, Some(&mut bytes)) };
    match status {
        ERROR_SUCCESS => {}
        ERROR_FILE_NOT_FOUND => return Ok(None),
        other => return Err(other.to_hresult().into()),
    }
    let mut text = vec![0u16; (bytes as usize).div_ceil(2)];
    // SAFETY: `text` has as many bytes as `bytes` says, and outlives the call.
    let status = unsafe {
        let start = Some(text.as_mut_ptr().cast());
        RegGetValueW(place, &key, &name, kind, None, start, Some(&mut bytes))
    };
    if status != ERROR_SUCCESS {
        return Err(status.to_hresult().into());
    }
    text.truncate(bytes as usize / 2);
    Ok(Some(text))
}

/// The names of the keys in a key. A missing one has none.
pub fn keys(place: HKEY, key: &str) -> Result<Vec<String>> {
    let mut open = HKEY::default();
    // SAFETY: the text outlives the call, and `open` is closed below.
    let status = unsafe { RegOpenKeyExW(place, &HSTRING::from(key), None, KEY_READ, &mut open) };
    match status {
        ERROR_SUCCESS => {}
        ERROR_FILE_NOT_FOUND => return Ok(Vec::new()),
        other => return Err(Error::from(other.to_hresult())),
    }
    let mut names = Vec::new();
    loop {
        // The longest name that Windows allows, and a zero.
        let mut name = [0u16; 256];
        let mut length = name.len() as u32;
        let at = names.len() as u32;
        // SAFETY: `length` is the size of `name`, and both outlive the call.
        let status = unsafe {
            let start = Some(PWSTR(name.as_mut_ptr()));
            RegEnumKeyExW(open, at, start, &mut length, None, None, None, None)
        };
        if status != ERROR_SUCCESS {
            break;
        }
        names.push(String::from_utf16_lossy(&name[..length as usize]));
    }
    // SAFETY: opened above and not used after this.
    let _ = unsafe { RegCloseKey(open) };
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

    const WINDOWS: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

    #[test]
    fn reads_what_every_windows_has() {
        let place = HKEY_LOCAL_MACHINE;
        let root = text(place, WINDOWS, "SystemRoot").unwrap().unwrap();
        assert_eq!(
            root.to_lowercase(),
            std::env::var("SystemRoot").unwrap().to_lowercase()
        );
        assert_eq!(text(place, WINDOWS, "NoSuchValue").unwrap(), None);
        let hosts = r"SYSTEM\CurrentControlSet\Services\LanmanWorkstation";
        assert!(texts(place, hosts, "DependOnService").unwrap().len() > 1);
        assert!(
            keys(place, "SOFTWARE")
                .unwrap()
                .iter()
                .any(|key| key == "Microsoft")
        );
        assert!(keys(place, r"SOFTWARE\NoSuchKey").unwrap().is_empty());
    }
}
