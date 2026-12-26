//! Asks Windows for the lists of programs, connections, and windows. Needs no rights.

use std::ffi::c_void;
use std::mem::offset_of;
use std::net::{IpAddr, SocketAddr};
use std::process;

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{
    ERROR_INSUFFICIENT_BUFFER, HWND, LPARAM, NO_ERROR, STATUS_INFO_LENGTH_MISMATCH, WIN32_ERROR,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP_STATE, MIB_TCP_STATE_ESTAB, MIB_TCP_STATE_LISTEN,
    MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
};
use windows::Win32::Networking::WinSock::{ADDRESS_FAMILY, AF_INET, AF_INET6};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

use super::buffer::{Buffer, Plain};
use super::world::{Connection, Running, World};

impl World {
    /// Takes about 10 ms. `None` if Windows does not tell everything: half a look could hide the
    /// reason why something has to stay.
    pub fn now() -> Option<World> {
        let (connections, closing) = connections()?;
        let windows = seen_windows()?.into_iter().map(owner).collect();
        let programs = programs()?;
        let me = programs.iter().find(|program| program.id == process::id());
        Some(World {
            session: me?.session,
            connections,
            closing,
            windows,
            programs,
        })
    }
}

/// The start of `SYSTEM_PROCESS_INFORMATION`. Microsoft's own header calls most of it reserved.
/// The toolhelp functions are documented, but tell neither the creation time nor the memory, and
/// the programs that cannot be opened would then have no creation time at all.
#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    next: u32,
    threads: u32,
    private_working_set: u64,
    faults: [u32; 2],
    cycles: u64,
    created: u64,
    user_time: u64,
    kernel_time: u64,
    name: [u64; 2],
    priority: u64,
    id: u64,
    parent: u64,
    handles: u32,
    session: u32,
    /// Counters of memory and of reading.
    others: [u64; 17],
    written: u64,
    other_transfers: u64,
}

const _: () = assert!(offset_of!(Entry, written) == 240 && size_of::<Entry>() == 256);

// SAFETY: only numbers.
unsafe impl Plain for Entry {}

fn programs() -> Option<Vec<Running>> {
    let list = list(|to, size| {
        // SAFETY: `to` has room for `size` bytes.
        let status = unsafe { NtQuerySystemInformation(SystemProcessInformation, to, *size, size) };
        match status {
            STATUS_INFO_LENGTH_MISMATCH => Some(false),
            status => status.is_ok().then_some(true),
        }
    })?;
    let mut programs = Vec::new();
    let mut at = 0;
    loop {
        let entry: Entry = list.read(at)?;
        let name = list.text(at + offset_of!(Entry, name))?;
        programs.push(Running {
            id: u32::try_from(entry.id).ok()?,
            parent: u32::try_from(entry.parent).ok()?,
            created: entry.created,
            name: String::from_utf16_lossy(&name).to_lowercase(),
            memory: entry.private_working_set,
            cpu: entry.user_time + entry.kernel_time,
            written: entry.written,
            session: entry.session,
        });
        if entry.next == 0 {
            return Some(programs);
        }
        at += entry.next as usize;
    }
}

// SAFETY: only numbers.
unsafe impl Plain for MIB_TCPROW_OWNER_PID {}
// SAFETY: only numbers.
unsafe impl Plain for MIB_TCP6ROW_OWNER_PID {}

type Ends = (SocketAddr, SocketAddr);

/// Connections and waiting programs, and the ends of connections that are opening or closing.
fn connections() -> Option<(Vec<Connection>, Vec<Ends>)> {
    // The numbers are in network order.
    let address = |ip: IpAddr, port: u32| SocketAddr::new(ip, u16::from_be(port as u16));
    let v4 = |ip: u32, port| address(ip.to_ne_bytes().into(), port);
    // The same connection must look the same at both ends, also if only one is IPv6.
    let v6 = |ip: [u8; 16], port| address(IpAddr::from(ip).to_canonical(), port);

    let (mut connections, mut closing) = (Vec::new(), Vec::new());
    let mut add = |id: u32, state: u32, local: SocketAddr, remote: SocketAddr| {
        let remote = match MIB_TCP_STATE(state as i32) {
            MIB_TCP_STATE_LISTEN => None,
            MIB_TCP_STATE_ESTAB => Some(remote),
            _ => return closing.push((local, remote)),
        };
        connections.push(Connection { id, local, remote });
    };
    for row in table::<MIB_TCPROW_OWNER_PID>(AF_INET)? {
        let local = v4(row.dwLocalAddr, row.dwLocalPort);
        let remote = v4(row.dwRemoteAddr, row.dwRemotePort);
        add(row.dwOwningPid, row.dwState, local, remote);
    }
    for row in table::<MIB_TCP6ROW_OWNER_PID>(AF_INET6)? {
        let local = v6(row.ucLocalAddr, row.dwLocalPort);
        let remote = v6(row.ucRemoteAddr, row.dwRemotePort);
        add(row.dwOwningPid, row.dwState, local, remote);
    }
    Some((connections, closing))
}

fn table<Row: Plain>(family: ADDRESS_FAMILY) -> Option<Vec<Row>> {
    let list = list(|to, size| {
        let (family, kind) = (family.0.into(), TCP_TABLE_OWNER_PID_ALL);
        // SAFETY: `to` has room for `size` bytes.
        let error = unsafe { GetExtendedTcpTable(Some(to), size, false, family, kind, 0) };
        match WIN32_ERROR(error) {
            NO_ERROR => Some(true),
            ERROR_INSUFFICIENT_BUFFER => Some(false),
            _ => None,
        }
    })?;
    let count: u32 = list.read(0)?;
    (0..count as usize)
        .map(|row| list.read(size_of::<u32>() + row * size_of::<Row>()))
        .collect()
}

/// Asks for a list of unknown length. `ask` gets a place and its size in bytes, puts the size it
/// needs there, and answers whether that was enough, or `None` if anything else went wrong.
fn list(ask: impl Fn(*mut c_void, &mut u32) -> Option<bool>) -> Option<Buffer> {
    let mut size = 1 << 20;
    // The list can grow between two tries, but not again and again by more than the spare room.
    for _ in 0..5 {
        let mut list = Buffer::new(size as usize);
        if ask(list.start(), &mut size)? {
            return Some(list);
        }
        size += 1 << 16;
    }
    None
}

/// Those that a person can see.
pub(super) fn seen_windows() -> Option<Vec<HWND>> {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: `add` gets the address of `windows`, which outlives the call.
    unsafe { EnumWindows(Some(add), LPARAM(&raw mut windows as isize)) }.ok()?;
    windows.retain(|window| is_seen(*window));
    Some(windows)
}

/// # Safety
/// `windows` is the address of a list of windows that nobody else uses.
unsafe extern "system" fn add(window: HWND, windows: LPARAM) -> BOOL {
    // SAFETY: promised by the caller.
    unsafe { (*(windows.0 as *mut Vec<HWND>)).push(window) };
    true.into()
}

/// Also true for windows on another desktop and for minimized ones.
fn is_seen(window: HWND) -> bool {
    // SAFETY: these only ask, and answer 0 for a window that is gone.
    let (visible, title, style) = unsafe {
        (
            IsWindowVisible(window).as_bool(),
            GetWindowTextLengthW(window),
            GetWindowLongW(window, GWL_EXSTYLE) as u32,
        )
    };
    // Windows makes such a window for every program in a console. It can be seen only if it belongs
    // to the window of a terminal.
    let is_helper = title == 0 && style & WS_EX_TOOLWINDOW.0 != 0;
    if is_helper {
        // SAFETY: only asks.
        let terminal = unsafe { GetWindow(window, GW_OWNER) };
        return terminal.is_ok_and(is_seen);
    }
    visible
}

/// The id of the program that made it.
pub(super) fn owner(window: HWND) -> u32 {
    let mut id = 0;
    // SAFETY: the pointer outlives the call.
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    id
}
