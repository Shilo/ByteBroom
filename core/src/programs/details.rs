//! Reads what one program was started with. Such texts can hold secrets, so nothing here may be
//! logged, stored, or shown.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;

use windows::Wdk::System::Threading::ProcessBasicInformation;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{
    EqualSid, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, PSID,
    TOKEN_INFORMATION_CLASS, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER, TokenElevation,
    TokenIntegrityLevel, TokenUser,
};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::{
    GetCurrentProcess, IsWow64Process, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_VM_READ,
};

use super::buffer::{Buffer, Plain};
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
    // SAFETY: always valid, and never has to be closed.
    let own = Token::of(unsafe { GetCurrentProcess() })?;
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

/// Room for a `TOKEN_USER` or a `TOKEN_MANDATORY_LABEL` with the longest id behind it.
type Answer = [u64; 16];

impl Token {
    fn of(program: HANDLE) -> Option<Token> {
        let mut token = HANDLE::default();
        // SAFETY: the pointer outlives the call.
        unsafe { OpenProcessToken(program, TOKEN_QUERY, &mut token) }.ok()?;
        // SAFETY: the handle is new, and nobody else closes it.
        Some(Token(unsafe { OwnedHandle::from_raw_handle(token.0) }))
    }

    /// Windows refuses to answer a question about a single number if there is room for more.
    fn ask<T: Plain + Default>(&self, what: TOKEN_INFORMATION_CLASS) -> Option<T> {
        let mut answer = T::default();
        let to = Some((&raw mut answer).cast());
        let (token, size) = (HANDLE(self.0.as_raw_handle()), size_of::<T>() as u32);
        // SAFETY: `answer` has room for `size` bytes, and any bytes make a valid one.
        unsafe { GetTokenInformation(token, what, to, size, &mut 0) }.ok()?;
        Some(answer)
    }

    fn is_elevated(&self) -> Option<bool> {
        /// What ordinary programs have.
        const MEDIUM: u32 = 0x2000;
        let elevated: u32 = self.ask(TokenElevation)?;
        let label: Answer = self.ask(TokenIntegrityLevel)?;
        // SAFETY: Windows filled `label`, and the id in it points into it and is valid. Its last
        // number is the level.
        let level = unsafe {
            let id: PSID = (*label.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
            let count = *GetSidSubAuthorityCount(id);
            *GetSidSubAuthority(id, u32::from(count).checked_sub(1)?)
        };
        Some(elevated != 0 || level > MEDIUM)
    }

    fn is_same_user(&self, other: &Token) -> Option<bool> {
        let (user, other): (Answer, Answer) = (self.ask(TokenUser)?, other.ask(TokenUser)?);
        // SAFETY: Windows filled both, and the ids in them point into them and are valid.
        let same = unsafe {
            let user: PSID = (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            let other: PSID = (*other.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            EqualSid(user, other).is_ok()
        };
        Some(same)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
