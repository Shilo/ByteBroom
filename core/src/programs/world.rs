//! One look at everything that runs, as plain data. Nothing here asks Windows, so rules can be
//! tested with invented programs. `look` fills it in.

use std::collections::{BTreeSet, HashSet};
use std::net::SocketAddr;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// Windows gives it to another program soon after this one ended. Compare with `is`.
    pub id: u32,
    /// The id of the program that started it. That one can be gone, see `World::parent_of`.
    pub parent: u32,
    /// In units of 100 ns since 1601, like `procStart` in Claude's session files.
    pub created: u64,
    /// The file name in lower case, such as `node.exe`.
    pub name: String,
    /// Bytes of memory that it shares with nobody.
    pub memory: u64,
    /// Processor time so far, in units of 100 ns.
    pub cpu: u64,
    /// Bytes written so far.
    pub written: u64,
    pub session: u32,
}

impl Running {
    /// Whether both are the same program, maybe seen at different times.
    pub fn is(&self, other: &Running) -> bool {
        (self.id, self.created) == (other.id, other.created)
    }

    /// A number stays with a child after its parent ended. A program with that number that
    /// started later is somebody else.
    fn started(&self, child: &Running) -> bool {
        self.id == child.parent && self.id != child.id && self.created <= child.created
    }
}

/// One end of a TCP connection, or a program that waits for one.
pub struct Connection {
    pub id: u32,
    pub local: SocketAddr,
    /// `None` for a program that listens.
    pub remote: Option<SocketAddr>,
}

/// Who is connected to the ports of a program.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Clients {
    /// The ids of programs on this PC. The program itself can be one of them.
    pub programs: BTreeSet<u32>,
    /// Somebody who is not a program on this PC, such as another computer.
    pub others: bool,
}

#[derive(Default)]
pub struct World {
    pub programs: Vec<Running>,
    /// Open connections, and programs that wait for one.
    pub connections: Vec<Connection>,
    /// Both ends of connections that ended in the last 2 minutes, or are just opening or closing.
    /// Windows keeps no program for most of them.
    pub closing: Vec<(SocketAddr, SocketAddr)>,
    /// The ids of programs with a window that a person can see.
    pub windows: HashSet<u32>,
    /// The Windows session that ByteBroom runs in. Windows of other sessions cannot be seen.
    pub session: u32,
}

impl World {
    /// The program that started this one, if it still runs.
    pub fn parent_of(&self, program: &Running) -> Option<&Running> {
        self.programs.iter().find(|parent| parent.started(program))
    }

    /// Everything that this program started, and what those started. A parent always comes before
    /// its children. Also works for a program that has ended, as long as its id is held.
    pub fn below(&self, program: &Running) -> Vec<&Running> {
        let mut below: Vec<&Running> = Vec::new();
        let mut above = program;
        let mut next = 0;
        loop {
            for child in self.programs.iter().filter(|child| above.started(child)) {
                // Two programs that started in the same moment can name each other as parents.
                if !child.is(program) && !below.iter().any(|known| known.is(child)) {
                    below.push(child);
                }
            }
            let Some(child) = below.get(next) else {
                return below;
            };
            above = child;
            next += 1;
        }
    }

    /// The TCP ports it listens on, sorted.
    pub fn ports(&self, id: u32) -> Vec<u16> {
        let listens = |end: &&Connection| end.id == id && end.remote.is_none();
        let ports = self.connections.iter().filter(listens);
        let ports: BTreeSet<u16> = ports.map(|end| end.local.port()).collect();
        ports.into_iter().collect()
    }

    /// Also counts a client that another program accepted for this one, or on the same port.
    pub fn clients(&self, id: u32) -> Clients {
        let ports = self.ports(id);
        let mut clients = Clients::default();
        for here in &self.connections {
            let Some(remote) = here.remote else { continue };
            if !ports.contains(&here.local.port()) {
                continue;
            }
            // Windows lists both ends if both are on this PC.
            let is_other_end =
                |end: &&Connection| end.local == remote && end.remote == Some(here.local);
            match self.connections.iter().find(is_other_end) {
                Some(client) => _ = clients.programs.insert(client.id),
                None => clients.others = true,
            }
        }
        clients
    }

    /// Whether somebody was connected to it a moment ago. A client that asks again and again is
    /// only connected for seconds.
    pub fn had_clients(&self, id: u32) -> bool {
        let ports = self.ports(id);
        self.closing.iter().any(|(local, remote)| {
            // Often only the other end is still listed.
            let is_here = remote.ip().is_loopback() || remote.ip() == local.ip();
            ports.contains(&local.port()) || is_here && ports.contains(&remote.port())
        })
    }

    pub fn has_window(&self, id: u32) -> bool {
        self.windows.contains(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(id: u32, parent: u32, created: u64) -> Running {
        Running {
            id,
            parent,
            created,
            ..Running::default()
        }
    }

    fn world(programs: &[(u32, u32, u64)]) -> World {
        World {
            programs: programs.iter().map(|p| program(p.0, p.1, p.2)).collect(),
            ..World::default()
        }
    }

    fn ids(programs: Vec<&Running>) -> Vec<u32> {
        programs.iter().map(|program| program.id).collect()
    }

    #[test]
    fn a_younger_program_with_the_same_number_is_no_parent() {
        let world = world(&[(4, 0, 10), (8, 4, 20), (12, 8, 15), (16, 99, 30)]);
        let parent = |place: usize| world.parent_of(&world.programs[place]).map(|p| p.id);
        assert_eq!(parent(1), Some(4));
        assert_eq!(parent(2), None);
        assert_eq!(parent(3), None);
        assert_eq!(ids(world.below(&world.programs[0])), [8]);
    }

    #[test]
    fn finds_everything_below_with_parents_first() {
        let world = world(&[(20, 16, 4), (16, 12, 3), (12, 4, 2), (24, 12, 3), (4, 0, 1)]);
        assert_eq!(ids(world.below(&program(4, 0, 1))), [12, 16, 24, 20]);
        assert!(world.below(&program(20, 16, 4)).is_empty());
    }

    #[test]
    fn a_circle_of_parents_ends() {
        let world = world(&[(4, 12, 1), (8, 4, 1), (12, 8, 1), (0, 0, 0)]);
        assert_eq!(ids(world.below(&world.programs[0])), [8, 12]);
        assert!(world.below(&world.programs[3]).is_empty());
        assert_eq!(world.parent_of(&world.programs[3]), None);
    }

    fn end(id: u32, local: &str, remote: Option<&str>) -> Connection {
        Connection {
            id,
            local: local.parse().unwrap(),
            remote: remote.map(|remote| remote.parse().unwrap()),
        }
    }

    #[test]
    fn names_the_clients_of_a_port() {
        let world = World {
            connections: vec![
                end(4, "[::]:5173", None),
                end(4, "0.0.0.0:5173", None),
                end(4, "127.0.0.1:80", None),
                end(4, "127.0.0.1:5173", Some("127.0.0.1:50000")),
                end(8, "127.0.0.1:50000", Some("127.0.0.1:5173")),
                // A client of somebody else is none.
                end(4, "127.0.0.1:50001", Some("127.0.0.1:9999")),
                end(12, "127.0.0.1:9999", None),
            ],
            ..World::default()
        };
        assert_eq!(world.ports(4), [80, 5173]);
        let clients = world.clients(4);
        assert_eq!(clients.programs, BTreeSet::from([8]));
        assert!(!clients.others);
        assert_eq!(world.clients(8), Clients::default());
    }

    #[test]
    fn remembers_clients_that_just_left() {
        let mut world = World {
            connections: vec![end(4, "127.0.0.1:5173", None)],
            ..World::default()
        };
        let pair = |a: &str, b: &str| (a.parse().unwrap(), b.parse().unwrap());
        for (closing, expected) in [
            (pair("127.0.0.1:5173", "127.0.0.1:50000"), true),
            (pair("127.0.0.1:50000", "127.0.0.1:5173"), true),
            (pair("192.0.2.1:50000", "192.0.2.1:5173"), true),
            // The same number on another computer.
            (pair("192.0.2.1:50000", "192.0.2.7:5173"), false),
            (pair("127.0.0.1:50000", "127.0.0.1:80"), false),
        ] {
            world.closing = vec![closing];
            assert_eq!(world.had_clients(4), expected, "{closing:?}");
        }
    }

    #[test]
    fn notices_a_client_on_another_computer() {
        let world = World {
            connections: vec![
                end(4, "0.0.0.0:5173", None),
                end(4, "192.0.2.1:5173", Some("192.0.2.7:50000")),
            ],
            ..World::default()
        };
        let clients = world.clients(4);
        assert!(clients.others && clients.programs.is_empty());
    }
}
