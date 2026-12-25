//! Reads what one program was started with. Such texts can hold secrets, so nothing here may be
//! logged, stored, or shown.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;

use windows::Wdk::System::Threading::ProcessBasicInformation;
use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    EqualSid, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, PSID,
    TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TokenElevation, TokenIntegrityLevel, TokenUser,
};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::{
    GetCurrentProcess, IsWow64Process, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_VM_READ,
};
use windows::core::PWSTR;

use super::buffer::Buffer;
use super::handle::Handle;
use super::world::Running;

pub struct Details {
    /// The program file.
    pub path: PathBuf,
    /// The first one is the program, as whoever started it wrote it.
    pub arguments: Vec<String>,
    /// The working folder. Can end with a backslash.
    pub folder: PathBuf,
    /// Only the environment variables that were asked for.
    pub variables: HashMap<&'static str, String>,
    /// Runs as administrator, or otherwise with more rights than ordinary programs.
    pub elevated: bool,
    /// Belongs to the person who runs ByteBroom.
    pub same_user: bool,
}

/// Names no contents, so that no failing test and no panic can show them.
impl fmt::Debug for Details {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Details(not shown)")
    }
}

/// `None` if the program has ended, or if anything about it cannot be read. That is always so for
/// 32-bit programs, and for a moment while a program starts, because Windows moves its variables
/// then.
pub fn details(program: &Running, variables: &[&'static str]) -> Option<Details> {
    let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ;
    let handle = Handle::open(program, rights).ok()?;
    let token = Token::of(handle.raw())?;
    let own = Token::own()?;
    let start = Start::of(&handle)?;
    Some(Details {
        path: handle.path()?,
        arguments: handle.arguments()?,
        folder: start.folder(&handle)?,
        variables: start.variables(&handle, variables)?,
        elevated: token.is_elevated()?,
        same_user: token.is_same_user(&own)?,
    })
}

/// What Windows calls the person who runs ByteBroom, such as `S-1-5-21-1-2-3-1001`.
pub(crate) fn own_id() -> Option<String> {
    let user = Token::own()?.id(TokenUser)?;
    let mut text = PWSTR::null();
    // SAFETY: `user` outlives the call that reads it. The text ends with a zero, and nobody else
    // uses or frees it.
    unsafe {
        ConvertSidToStringSidW(user.raw(), &mut text).ok()?;
        let copy = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.0.cast())));
        copy
    }
}

/// `RTL_USER_PROCESS_PARAMETERS`, which Windows keeps inside of every program. Not documented,
/// but there is no other way to the folder and the variables.
struct Start(Buffer);

impl Start {
    const FOLDER: usize = 0x38;
    const VARIABLES: usize = 0x80;
    const VARIABLES_SIZE: usize = 0x3F0;

    fn of(program: &Handle) -> Option<Start> {
        let mut is_32_bit = true.into();
        // SAFETY: the pointer outlives the call.
        unsafe { IsWow64Process(program.raw(), &mut is_32_bit) }.ok()?;
        // Those keep a second copy elsewhere, and this one gets old.
        if is_32_bit.as_bool() {
            return None;
        }
        // `PROCESS_BASIC_INFORMATION`: its second value is the address of the `PEB`.
        let mut basic = Buffer::new(48);
        program.ask(ProcessBasicInformation, &mut basic)?;
        let peb = copy(program, basic.read(8)?, 0x28)?;
        let parameters = copy(program, peb.read(0x20)?, Self::VARIABLES_SIZE + 8)?;
        Some(Start(parameters))
    }

    fn folder(&self, program: &Handle) -> Option<PathBuf> {
        let length = self.0.read::<u16>(Self::FOLDER)?.into();
        let folder = copy(program, self.0.read(Self::FOLDER + 8)?, length)?;
        Some(OsString::from_wide(&folder.units(0, length)?).into())
    }

    /// The other variables are copied for a moment, because they can be anywhere in the block.
    fn variables(
        &self,
        program: &Handle,
        names: &[&'static str],
    ) -> Option<HashMap<&'static str, String>> {
        let size = usize::try_from(self.0.read::<u64>(Self::VARIABLES_SIZE)?).ok()?;
        let block = copy(program, self.0.read(Self::VARIABLES)?, size)?;
        pick(&block.units(0, size)?, names)
    }
}

/// Picks variables out of a block of `NAME=value` texts. Each ends with a zero, the block with one
/// more. `None` if a wanted value is no valid text.
fn pick(block: &[u16], names: &[&'static str]) -> Option<HashMap<&'static str, String>> {
    let mut picked = HashMap::new();
    let texts = block.split(|unit| *unit == 0);
    for text in texts.take_while(|text| !text.is_empty()) {
        let Some(end) = text.iter().position(|unit| *unit == u16::from(b'=')) else {
            continue;
        };
        let name = String::from_utf16_lossy(&text[..end]);
        // Windows does not care about upper and lower case here.
        if let Some(name) = names.iter().find(|known| known.eq_ignore_ascii_case(&name)) {
            let value = String::from_utf16(&text[end + 1..]).ok()?;
            // Windows would use the first one too.
            picked.entry(*name).or_insert(value);
        }
    }
    Some(picked)
}

/// Copies memory of another program.
fn copy(program: &Handle, from: u64, bytes: usize) -> Option<Buffer> {
    // The size comes from the other program, so it can be anything.
    const MOST: usize = 1 << 20;
    if bytes > MOST {
        return None;
    }
    let mut copy = Buffer::new(bytes);
    // SAFETY: `copy` has room for `bytes`. Windows checks the address in the other program.
    unsafe { ReadProcessMemory(program.raw(), from as _, copy.start(), bytes, None) }.ok()?;
    Some(copy)
}

/// Says who a program runs for, and with which rights.
struct Token(OwnedHandle);

/// A `TOKEN_USER` or a `TOKEN_MANDATORY_LABEL`. Both start with a pointer to an id, which is
/// further back in the same memory. So that memory must never move, and a `Buffer` does not.
struct Id(Buffer);

impl Id {
    /// Room for the longest id.
    const BYTES: usize = 128;

    fn raw(&self) -> PSID {
        PSID(self.0.read::<u64>(0).unwrap_or(0) as _)
    }
}

impl Token {
    /// The one of ByteBroom.
    fn own() -> Option<Token> {
        // SAFETY: always valid, and never has to be closed.
        Token::of(unsafe { GetCurrentProcess() })
    }

    fn of(program: HANDLE) -> Option<Token> {
        let mut token = HANDLE::default();
        // SAFETY: the pointer outlives the call.
        unsafe { OpenProcessToken(program, TOKEN_QUERY, &mut token) }.ok()?;
        // SAFETY: the handle is new, and nobody else closes it.
        Some(Token(unsafe { OwnedHandle::from_raw_handle(token.0) }))
    }

    /// Windows refuses to answer a question about a single number if there is room for more.
    fn ask(&self, what: TOKEN_INFORMATION_CLASS, bytes: usize) -> Option<Buffer> {
        let mut answer = Buffer::new(bytes);
        let token = HANDLE(self.0.as_raw_handle());
        // SAFETY: `answer` has room for `bytes`.
        unsafe { GetTokenInformation(token, what, Some(answer.start()), bytes as u32, &mut 0) }
            .ok()?;
        Some(answer)
    }

    fn id(&self, what: TOKEN_INFORMATION_CLASS) -> Option<Id> {
        self.ask(what, Id::BYTES).map(Id)
    }

    fn is_elevated(&self) -> Option<bool> {
        /// What ordinary programs have.
        const MEDIUM: u32 = 0x2000;
        let elevated: u32 = self.ask(TokenElevation, size_of::<u32>())?.read(0)?;
        let label = self.id(TokenIntegrityLevel)?;
        // SAFETY: Windows filled `label`, so its id is valid. The last number of it is the level.
        let level = unsafe {
            let count = *GetSidSubAuthorityCount(label.raw());
            *GetSidSubAuthority(label.raw(), u32::from(count).checked_sub(1)?)
        };
        Some(elevated != 0 || level > MEDIUM)
    }

    fn is_same_user(&self, other: &Token) -> Option<bool> {
        let (user, other) = (self.id(TokenUser)?, other.id(TokenUser)?);
        // SAFETY: Windows filled both, so their ids are valid.
        Some(unsafe { EqualSid(user.raw(), other.raw()) }.is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_who_runs_it() {
        let whoami = crate::reach::windows_folder().unwrap();
        let whoami = whoami.join("System32").join("whoami.exe");
        let said = std::process::Command::new(whoami)
            .args(["/user", "/fo", "csv", "/nh"])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&said.stdout).into_owned();
        let own = own_id().unwrap();
        assert!(said.contains(&format!("\"{own}\"")), "{own}");
        let own = || Token::own().unwrap();
        assert_eq!(own().is_same_user(&own()), Some(true));
    }

    fn block(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn picks_only_the_variables_that_were_asked_for() {
        let block = block("=C:=C:\\\0Secret=1\0claude_pid=12=3\0CLAUDE_PID=4\0Empty=\0\0Late=5\0");
        let picked = pick(&block, &["CLAUDE_PID", "Empty", "Late", "Missing"]).unwrap();
        let wanted = HashMap::from([("CLAUDE_PID", "12=3".into()), ("Empty", String::new())]);
        assert!(picked == wanted);
    }

    #[test]
    fn a_broken_value_is_not_guessed() {
        let mut block = block("Good=1\0Bad=");
        block.extend([0xD800, 0, 0]);
        assert!(pick(&block, &["Bad"]).is_none());
        assert!(pick(&block, &["Good"]).is_some());
    }
}
