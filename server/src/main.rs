//! OdysseyVI multiplayer server (OdysseyVI 1.1.3B46).
//!
//! A UDP relay: players join a room by its code; each player's character (where, which way, how fast,
//! their model and vehicle) is passed on at once to everyone else in the room, and the room's list of
//! players goes to all of them every second. It keeps no game state and talks to nothing but the players'
//! trainers. The messages are in `crates/victory-loader/src/mp_proto.rs`, shared with the trainer.
//!
//! ```text
//! odysseyvi-server [--port 7788] [--bind 0.0.0.0] [--rooms 64] [--log FILE]
//! ```
//!
//! Open the port for UDP on the machine's firewall (and the host's, on a rented server).

#[path = "../../crates/victory-loader/src/mp_proto.rs"]
#[allow(dead_code)] // the trainer's side of it too
mod proto;

use std::collections::HashMap;
use std::io::Write;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Where the server's lines also go (`--log FILE`; 1.1.3B47: a server started with Windows has no window).
static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// The time of day (UTC) a line is stamped with: the standard library has no time zones.
fn clock() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let day = secs % 86_400;
    format!("{:02}:{:02}:{:02} UTC", day / 3600, day % 3600 / 60, day % 60)
}

/// A line to the window and, with `--log`, to the file, stamped with the time (1.1.3B48).
fn say(line: &str) {
    let line = format!("[{}] {line}", clock());
    println!("{line}");
    if let Some(f) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = writeln!(f, "{line}");
    }
}

use proto::{Event, Msg, ROOM_MAX, TIMEOUT_SECS, What, clean};

/// One player in a room.
#[derive(Debug)]
struct Player {
    id: u16,
    name: String,
    room: String,
    last_heard: Instant,
    last_seq: u32,
    /// The last of their events written in the window (each comes three times; 1.1.3B51).
    last_event: u32,
}

/// Every room and player: what the server knows.
#[derive(Debug)]
struct Server {
    players: HashMap<SocketAddr, Player>,
    next_id: u16,
    rooms_max: usize,
    last_roster: Instant,
}

impl Server {
    fn new(rooms_max: usize, now: Instant) -> Self {
        Server { players: HashMap::new(), next_id: 1, rooms_max, last_roster: now }
    }

    fn in_room<'a>(&'a self, room: &'a str) -> impl Iterator<Item = (&'a SocketAddr, &'a Player)> + 'a {
        self.players.iter().filter(move |(_, p)| p.room == room)
    }

    /// "Running: 3 players in 2 rooms (up 1h 05m)", for the heartbeat line.
    fn heartbeat(&self, up: Duration) -> String {
        let (players, rooms) = (self.players.len(), self.rooms());
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let m = up.as_secs() / 60;
        format!("Running: {players} player{} in {rooms} room{} (up {}h {:02}m)", s(players), s(rooms), m / 60, m % 60)
    }

    fn rooms(&self) -> usize {
        let mut names: Vec<&str> = self.players.values().map(|p| p.room.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }

    /// The room's roster, to everyone in it.
    fn roster(&self, room: &str) -> Vec<(SocketAddr, Msg)> {
        let mut list: Vec<(u16, String)> = self.in_room(room).map(|(_, p)| (p.id, p.name.clone())).collect();
        list.sort_unstable();
        let msg = Msg::Roster(list);
        self.in_room(room).map(|(a, _)| (*a, msg.clone())).collect()
    }

    /// A number no one in the server has.
    fn fresh_id(&mut self) -> u16 {
        loop {
            let id = self.next_id;
            self.next_id = self.next_id.checked_add(1).unwrap_or(1).max(1);
            if !self.players.values().any(|p| p.id == id) {
                return id;
            }
        }
    }

    /// What to send, for one datagram that came in.
    fn handle(&mut self, from: SocketAddr, msg: Msg, now: Instant) -> Vec<(SocketAddr, Msg)> {
        match msg {
            Msg::Hello { room, name, .. } => {
                let (room, name) = (clean(&room), clean(&name));
                if room.is_empty() || name.is_empty() {
                    return vec![(from, Msg::Refused { reason: "A room code and a name are needed".into() })];
                }
                if let Some(p) = self.players.get_mut(&from) {
                    // Already in (a Welcome was lost): say so again.
                    p.last_heard = now;
                    let (id, room) = (p.id, p.room.clone());
                    let players = self.in_room(&room).count() as u8;
                    return vec![(from, Msg::Welcome { id, players })];
                }
                let here = self.in_room(&room).count();
                if here >= ROOM_MAX {
                    return vec![(from, Msg::Refused { reason: format!("The room is full ({ROOM_MAX} players)") })];
                }
                if here == 0 && self.rooms() >= self.rooms_max {
                    return vec![(from, Msg::Refused { reason: "The server has no room for another game".into() })];
                }
                let id = self.fresh_id();
                say(&format!("{name} joined room {room} as player {id} from {from}"));
                self.players.insert(from, Player { id, name, room: room.clone(), last_heard: now, last_seq: 0, last_event: 0 });
                let mut out = vec![(from, Msg::Welcome { id, players: (here + 1) as u8 })];
                out.extend(self.roster(&room));
                out
            }
            Msg::State(mut state) => {
                let Some(p) = self.players.get_mut(&from) else {
                    // Not joined (the server restarted, or they timed out): they must say hello again.
                    return vec![(from, Msg::Refused { reason: "Not in a room: joining again".into() })];
                };
                p.last_heard = now;
                // Late ones are dropped (UDP can reorder); a trainer that started again counts from 0.
                if state.seq <= p.last_seq && p.last_seq - state.seq < 1000 {
                    return Vec::new();
                }
                p.last_seq = state.seq;
                state.id = p.id;
                let room = p.room.clone();
                let msg = Msg::Other(state);
                self.in_room(&room).filter(|(a, _)| **a != from).map(|(a, _)| (*a, msg.clone())).collect()
            }
            Msg::Event(e) => {
                let Some(p) = self.players.get_mut(&from) else {
                    return vec![(from, Msg::Refused { reason: "Not in a room: joining again".into() })];
                };
                p.last_heard = now;
                // Each new event once in the window (1.1.3B51): chat lines in full, spawns in short.
                if e.n > p.last_event || p.last_event - e.n > 1000 {
                    p.last_event = e.n;
                    match &e.what {
                        What::Chat(text) => say(&format!("[{}] {}: {}", p.room, p.name, text)),
                        What::Spawn { kind, .. } => {
                            say(&format!("{} spawned a {}", p.name, if *kind == proto::SPAWN_PERSON { "person" } else { "vehicle" }))
                        }
                        What::Unspawn => say(&format!("{} cleared what they spawned", p.name)),
                    }
                }
                let relay = Msg::Relay(Event { from: p.id, n: e.n, what: e.what });
                let room = p.room.clone();
                self.in_room(&room).filter(|(a, _)| **a != from).map(|(a, _)| (*a, relay.clone())).collect()
            }
            Msg::Ping(t) => {
                if let Some(p) = self.players.get_mut(&from) {
                    p.last_heard = now;
                }
                vec![(from, Msg::Pong(t))]
            }
            Msg::Bye => match self.players.remove(&from) {
                Some(p) => {
                    say(&format!("{} left room {}", p.name, p.room));
                    self.roster(&p.room)
                }
                None => Vec::new(),
            },
            // Only the server sends these.
            Msg::Welcome { .. } | Msg::Refused { .. } | Msg::Other(_) | Msg::Roster(_) | Msg::Pong(_) | Msg::Relay(_) => Vec::new(),
        }
    }

    /// Once in a while: players not heard from dropped, and every room's roster sent (each second).
    fn sweep(&mut self, now: Instant) -> Vec<(SocketAddr, Msg)> {
        let quiet: Vec<SocketAddr> = self
            .players
            .iter()
            .filter(|(_, p)| now.duration_since(p.last_heard) > Duration::from_secs(TIMEOUT_SECS))
            .map(|(a, _)| *a)
            .collect();
        for a in &quiet {
            if let Some(p) = self.players.remove(a) {
                say(&format!("{} timed out of room {}", p.name, p.room));
            }
        }
        if now.duration_since(self.last_roster) < Duration::from_secs(1) {
            return Vec::new();
        }
        self.last_roster = now;
        let mut rooms: Vec<String> = self.players.values().map(|p| p.room.clone()).collect();
        rooms.sort_unstable();
        rooms.dedup();
        rooms.iter().flat_map(|r| self.roster(r)).collect()
    }
}

fn main() {
    let mut port = proto::PORT;
    let mut bind = "0.0.0.0".to_string();
    let mut rooms = 64usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or(port),
            "--bind" => bind = args.next().unwrap_or(bind),
            "--rooms" => rooms = args.next().and_then(|v| v.parse().ok()).unwrap_or(rooms),
            "--log" => {
                if let Some(path) = args.next() {
                    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                        Ok(f) => *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(f),
                        Err(e) => eprintln!("couldn't open the log {path}: {e}"),
                    }
                }
            }
            "--help" | "-h" => {
                println!("odysseyvi-server [--port {}] [--bind 0.0.0.0] [--rooms 64] [--log FILE]", proto::PORT);
                return;
            }
            other => eprintln!("not known, ignored: {other}"),
        }
    }
    let socket = match UdpSocket::bind((bind.as_str(), port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("couldn't listen on {bind}:{port} (UDP): {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = socket.set_read_timeout(Some(Duration::from_millis(200))) {
        eprintln!("couldn't set the socket's timeout: {e}");
        std::process::exit(1);
    }
    say(&format!("OdysseyVI multiplayer server (protocol {}) on {bind}:{port} (UDP), up to {rooms} rooms of {ROOM_MAX}", proto::VERSION));
    let started = Instant::now();
    let mut server = Server::new(rooms, started);
    // 1.1.3B48: a line every 30 seconds, so a window watching the server (or its log) shows it's alive.
    let mut last_beat = started;
    say(&server.heartbeat(Duration::ZERO));
    let mut buf = [0u8; 2048];
    loop {
        let now = Instant::now();
        if let Ok((n, from)) = socket.recv_from(&mut buf)
            && let Some(msg) = Msg::decode(&buf[..n])
        {
            for (to, out) in server.handle(from, msg, now) {
                let _ = socket.send_to(&out.encode(), to);
            }
        }
        for (to, out) in server.sweep(Instant::now()) {
            let _ = socket.send_to(&out.encode(), to);
        }
        if last_beat.elapsed() >= Duration::from_secs(30) {
            last_beat = Instant::now();
            say(&server.heartbeat(started.elapsed()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::State;

    fn addr(n: u16) -> SocketAddr {
        SocketAddr::from(([10, 0, 0, 1], 40_000 + n))
    }

    fn hello(room: &str, name: &str) -> Msg {
        Msg::Hello { room: room.into(), name: name.into(), game: 0 }
    }

    #[test]
    fn players_join_and_see_each_other_only_in_their_room() {
        let t0 = Instant::now();
        let mut s = Server::new(4, t0);
        let out = s.handle(addr(1), hello("beach", "Ann"), t0);
        assert!(matches!(out[0], (a, Msg::Welcome { id: 1, players: 1 }) if a == addr(1)));
        let out = s.handle(addr(2), hello("beach", "Bo"), t0);
        assert!(matches!(out[0], (_, Msg::Welcome { id: 2, players: 2 })));
        // Both get the roster.
        assert_eq!(out.iter().filter(|(_, m)| matches!(m, Msg::Roster(r) if r.len() == 2)).count(), 2);
        s.handle(addr(3), hello("city", "Cy"), t0);
        // Ann's state goes to Bo only, with Ann's number.
        let out = s.handle(addr(1), Msg::State(State { seq: 1, x: 5.0, id: 99, ..State::default() }), t0);
        assert_eq!(out.len(), 1);
        assert!(matches!(&out[0], (a, Msg::Other(st)) if *a == addr(2) && st.id == 1 && st.x == 5.0));
        // A late one is dropped.
        assert!(s.handle(addr(1), Msg::State(State { seq: 1, ..State::default() }), t0).is_empty());
        // Ping answered; strangers' states refused.
        assert_eq!(s.handle(addr(1), Msg::Ping(7), t0), vec![(addr(1), Msg::Pong(7))]);
        assert!(matches!(s.handle(addr(9), Msg::State(State::default()), t0)[0].1, Msg::Refused { .. }));
    }

    #[test]
    fn chat_and_spawns_go_to_the_rest_of_the_room_from_the_sender() {
        let t0 = Instant::now();
        let mut s = Server::new(8, t0);
        s.handle(addr(1), hello("r", "Ann"), t0);
        s.handle(addr(2), hello("r", "Bo"), t0);
        s.handle(addr(3), hello("elsewhere", "Cy"), t0);
        let chat = Msg::Event(Event { from: 77, n: 5, what: What::Chat("hi".into()) });
        let out = s.handle(addr(1), chat.clone(), t0);
        assert_eq!(out.len(), 1);
        assert!(matches!(&out[0], (a, Msg::Relay(Event { from: 1, n: 5, what: What::Chat(t) })) if *a == addr(2) && t == "hi"));
        // The same event again (a copy) still goes on; the trainers use it once.
        assert_eq!(s.handle(addr(1), chat, t0).len(), 1);
        assert!(matches!(s.handle(addr(9), Msg::Event(Event { from: 0, n: 1, what: What::Unspawn }), t0)[0].1, Msg::Refused { .. }));
    }

    #[test]
    fn the_heartbeat_counts_players_rooms_and_time_up() {
        let t0 = Instant::now();
        let mut s = Server::new(4, t0);
        assert_eq!(s.heartbeat(Duration::ZERO), "Running: 0 players in 0 rooms (up 0h 00m)");
        s.handle(addr(1), hello("a", "A"), t0);
        assert_eq!(s.heartbeat(Duration::from_secs(3_900)), "Running: 1 player in 1 room (up 1h 05m)");
        assert!(clock().ends_with(" UTC") && clock().len() == 12);
    }

    #[test]
    fn full_rooms_and_too_many_rooms_are_refused() {
        let t0 = Instant::now();
        let mut s = Server::new(1, t0);
        for n in 0..ROOM_MAX as u16 {
            assert!(matches!(s.handle(addr(n), hello("one", "P"), t0)[0].1, Msg::Welcome { .. }));
        }
        assert!(matches!(s.handle(addr(100), hello("one", "P"), t0)[0].1, Msg::Refused { .. }));
        assert!(matches!(s.handle(addr(101), hello("two", "P"), t0)[0].1, Msg::Refused { .. }));
        assert!(matches!(s.handle(addr(102), hello("", "P"), t0)[0].1, Msg::Refused { .. }));
    }

    #[test]
    fn quiet_players_time_out_and_leavers_leave() {
        let t0 = Instant::now();
        let mut s = Server::new(4, t0);
        s.handle(addr(1), hello("r", "A"), t0);
        s.handle(addr(2), hello("r", "B"), t0);
        let out = s.handle(addr(2), Msg::Bye, t0);
        assert!(matches!(&out[0], (a, Msg::Roster(r)) if *a == addr(1) && r.len() == 1));
        let later = t0 + Duration::from_secs(TIMEOUT_SECS + 1);
        s.sweep(later);
        assert!(s.players.is_empty());
    }

    #[test]
    fn two_trainers_talk_through_a_real_socket() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        let at = server.local_addr().unwrap();
        let a = UdpSocket::bind("127.0.0.1:0").unwrap();
        let b = UdpSocket::bind("127.0.0.1:0").unwrap();
        for s in [&a, &b] {
            s.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        }
        let mut s = Server::new(4, Instant::now());
        let pump = |s: &mut Server| {
            let mut buf = [0u8; 2048];
            let (n, from) = server.recv_from(&mut buf).unwrap();
            for (to, m) in s.handle(from, Msg::decode(&buf[..n]).unwrap(), Instant::now()) {
                server.send_to(&m.encode(), to).unwrap();
            }
        };
        a.send_to(&hello("x", "A").encode(), at).unwrap();
        pump(&mut s);
        b.send_to(&hello("x", "B").encode(), at).unwrap();
        pump(&mut s);
        a.send_to(&Msg::State(State { seq: 1, y: 42.0, ..State::default() }).encode(), at).unwrap();
        pump(&mut s);
        let mut buf = [0u8; 2048];
        let mut seen = None;
        for _ in 0..4 {
            let (n, _) = b.recv_from(&mut buf).unwrap();
            if let Some(Msg::Other(st)) = Msg::decode(&buf[..n]) {
                seen = Some(st);
                break;
            }
        }
        assert_eq!(seen.map(|st| (st.id, st.y)), Some((1, 42.0)));
    }
}
