//! The API keys that a person gave ByteBroom. Windows keeps them in its Credential Manager,
//! encrypted for this person. They are never written to a file, a log, or a command line.

use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
    CredWriteW,
};
use windows::core::{Error, HSTRING, PWSTR};

/// A debug build has keys of its own, so that a test cannot replace a real one.
const OWNER: &str = if cfg!(debug_assertions) {
    "ByteBroom debug"
} else {
    "ByteBroom"
};
/// Far more than any real key.
const LONGEST: usize = 500;

/// `service` is the name that Credential Manager shows.
pub fn save(service: &str, key: &str) -> Result<(), String> {
    let key = key.trim();
    // It goes into the header of a request, where other characters could add a second one.
    if key.is_empty() || key.len() > LONGEST || !key.bytes().all(|c| c.is_ascii_graphic()) {
        return Err("this is no API key".into());
    }
    let (target, user) = (target(service), HSTRING::from("API key"));
    let mut key = key.as_bytes().to_vec();
    let entry = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr().cast_mut()),
        UserName: PWSTR(user.as_ptr().cast_mut()),
        CredentialBlobSize: key.len() as u32,
        CredentialBlob: key.as_mut_ptr(),
        // For this person on this PC only.
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..CREDENTIALW::default()
    };
    // SAFETY: Everything that `entry` points to lives until the end of this function, and
    // Windows only reads it.
    unsafe { CredWriteW(&entry, 0) }.map_err(|error| error.to_string())
}

pub fn read(service: &str) -> Option<String> {
    let mut entry = std::ptr::null_mut();
    // SAFETY: On success `entry` points to memory of Windows until `CredFree`, and the key is
    // copied out of it before that.
    unsafe {
        CredReadW(&target(service), CRED_TYPE_GENERIC, None, &mut entry).ok()?;
        let (start, length) = ((*entry).CredentialBlob, (*entry).CredentialBlobSize);
        let key = if start.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(start, length as usize).to_vec()
        };
        CredFree(entry.cast());
        String::from_utf8(key).ok().filter(|key| !key.is_empty())
    }
}

/// It is fine if there is none.
pub fn remove(service: &str) -> Result<(), String> {
    // SAFETY: The name lives until the end of the call.
    match unsafe { CredDeleteW(&target(service), CRED_TYPE_GENERIC, None) } {
        Err(error) if error != Error::from(ERROR_NOT_FOUND) => Err(error.to_string()),
        _ => Ok(()),
    }
}

fn target(service: &str) -> HSTRING {
    HSTRING::from(format!("{OWNER}: {service} API key"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes away also when a test fails.
    struct Mine(String);

    impl Drop for Mine {
        fn drop(&mut self) {
            let _ = remove(&self.0);
        }
    }

    #[test]
    fn a_key_can_be_saved_replaced_and_removed() {
        let mine = Mine(format!("test {}", std::process::id()));
        let service = mine.0.as_str();
        assert_eq!(read(service), None);
        save(service, " lab-key-1\n").unwrap();
        assert_eq!(read(service).as_deref(), Some("lab-key-1"));
        save(service, "lab-key-2").unwrap();
        assert_eq!(read(service).as_deref(), Some("lab-key-2"));
        remove(service).unwrap();
        assert_eq!(read(service), None);
        assert_eq!(remove(service), Ok(()));
    }

    #[test]
    fn what_cannot_be_a_key_is_not_saved() {
        let mine = Mine(format!("no key {}", std::process::id()));
        let long = "k".repeat(LONGEST + 1);
        for no_key in ["", "  ", "two words", "a\r\nHost: b", "schlüssel", &long] {
            assert!(save(&mine.0, no_key).is_err(), "{no_key:?}");
        }
        assert_eq!(read(&mine.0), None);
    }
}
