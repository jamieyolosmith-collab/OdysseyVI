//! OdysseyVI 1.1.3B46: multiplayer, the trainer's side.
//!
//! Off unless the launcher sets a server (`VICTORY_MP_SERVER=host` or `host:port`, with
//! `VICTORY_MP_NAME` and `VICTORY_MP_ROOM`). Then a thread of ours talks to that server (and nothing else)
//! over UDP ([`proto`]): it joins the room, sends this player's character 20 times a second, and keeps the
//! latest of everyone else's. Each script frame ([`frame`]) hands it this player's character, and draws
//! each other player as a person of their model where they are: made once (a job), then moved there every
//! frame, smoothly when near, at once when far.
//!
//! This first version shows the other players on foot, where they are and which way they face (sliding,
//! not walking: their walk is the next step), and in a vehicle as a person at the vehicle's place. Nothing
//! of the game's own online services is used.

#[path = "mp_proto.rs"]
#[allow(dead_code)] // the server's side of it too
pub(crate) mod proto;

use std::collections::HashMap;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use proto::{Msg, State};

use super::super::{Thing, V3, b, call, cells, f, float, is, log, position, v3, vehicle_of, with, yes};
use super::{JOBS, Job, exists, heading, id, load_model, make_person, model_done};

/// The settings, from the launcher.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Config {
    pub server: String,
    pub name: String,
    pub room: String,
}

/// The server's address with its port (the default one if none is given).
pub(crate) fn with_port(server: &str) -> String {
    let s = server.trim();
    // An IPv6 address in brackets, or a name or IPv4 address with a port, is taken as it is.
    if s.starts_with('[') || s.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) {
        s.to_string()
    } else {
        format!("{s}:{}", proto::PORT)
    }
}

fn config() -> Option<Config> {
    let server = std::env::var("VICTORY_MP_SERVER").ok().filter(|s| !s.trim().is_empty())?;
    let name = std::env::var("VICTORY_MP_NAME").map(|n| proto::clean(&n)).ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "Player".into());
    let room = std::env::var("VICTORY_MP_ROOM").map(|r| proto::clean(&r)).ok().filter(|r| !r.is_empty()).unwrap_or_else(|| "odyssey".into());
    Some(Config { server: with_port(&server), name, room })
}

/// How the connection stands.
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) enum Status {
    #[default]
    Off,
    Connecting,
    Connected,
    Refused(String),
    Lost,
}

/// Another player.
#[derive(Clone, Debug)]
struct Remote {
    name: String,
    state: Option<State>,
    heard: Instant,
}

#[derive(Default)]
struct Shared {
    status: Status,
    config: Option<Config>,
    my_id: u16,
    delay_ms: Option<u32>,
    local: Option<State>,
    remotes: HashMap<u16, Remote>,
}

static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(|| Mutex::new(Shared::default()));
static ACTIVE: AtomicBool = AtomicBool::new(false);
static RECONNECT: AtomicBool = AtomicBool::new(false);

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// At install: with a server set, the network thread starts.
pub(crate) fn start() {
    let Some(cfg) = config() else { return };
    log(&format!("multiplayer: {} in room {} on {}", cfg.name, cfg.room, cfg.server));
    {
        let mut s = shared();
        s.status = Status::Connecting;
        s.config = Some(cfg.clone());
    }
    ACTIVE.store(true, Ordering::Relaxed);
    let _ = std::thread::Builder::new().name("odyssey-multiplayer".into()).spawn(move || net_main(cfg));
}

/// Asks for a new join (the menu's "Connect again").
pub(crate) fn reconnect() -> String {
    if !ACTIVE.load(Ordering::Relaxed) {
        return "Multiplayer is off: set a server in the launcher (Trainer page)".into();
    }
    RECONNECT.store(true, Ordering::Relaxed);
    "Connecting again…".into()
}

/// For the menu: status, room and server, this player's number, the delay.
pub(crate) fn summary() -> (String, String, String) {
    let s = shared();
    let status = match &s.status {
        Status::Off => "Off (set a server in the launcher)".to_string(),
        Status::Connecting => "Connecting…".to_string(),
        Status::Connected => match s.delay_ms {
            Some(ms) => format!("Connected ({ms} ms)"),
            None => "Connected".to_string(),
        },
        Status::Refused(why) => format!("Refused: {why}"),
        Status::Lost => "Lost the server: trying again".to_string(),
    };
    let (room, server) = s.config.as_ref().map_or((String::new(), String::new()), |c| (c.room.clone(), c.server.clone()));
    (status, room, server)
}

/// For the menu: the other players (number, name, where they are, if known).
pub(crate) fn players() -> Vec<(u16, String, Option<V3>)> {
    let s = shared();
    let mut out: Vec<(u16, String, Option<V3>)> =
        s.remotes.iter().map(|(id, r)| (*id, r.name.clone(), r.state.map(|st| v3(st.x, st.y, st.z)))).collect();
    out.sort_by_key(|p| p.0);
    out
}

/// Where another player is, if known (for "go to them").
pub(crate) fn where_is(player: u16) -> Option<V3> {
    let s = shared();
    s.remotes.get(&player).and_then(|r| r.state).map(|st| v3(st.x, st.y, st.z))
}

fn net_main(cfg: Config) {
    let socket = match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(e) => {
            log(&format!("multiplayer: no socket: {e}"));
            shared().status = Status::Refused("no network socket".into());
            return;
        }
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(20)));
    let start = Instant::now();
    let mut server: Option<SocketAddr> = None;
    let mut joined = false;
    let mut seq: u32 = 0;
    let (mut last_hello, mut last_send, mut last_ping, mut last_heard) = (None::<Instant>, Instant::now(), Instant::now(), Instant::now());
    let mut wait_until = Instant::now();
    let mut buf = [0u8; 2048];
    loop {
        let now = Instant::now();
        if RECONNECT.swap(false, Ordering::Relaxed) {
            if let Some(at) = server {
                let _ = socket.send_to(&Msg::Bye.encode(), at);
            }
            joined = false;
            server = None;
            last_hello = None;
            wait_until = now;
            shared().status = Status::Connecting;
        }
        // The address, looked up again until it's found (a name may not resolve at first).
        if server.is_none() && now >= wait_until {
            // IPv4 only: the socket is an IPv4 one.
            match cfg.server.to_socket_addrs().ok().and_then(|mut all| all.find(SocketAddr::is_ipv4)) {
                Some(at) => server = Some(at),
                None => {
                    log(&format!("multiplayer: {} not found; trying again in 5 s", cfg.server));
                    shared().status = Status::Refused(format!("{} not found", cfg.server));
                    wait_until = now + Duration::from_secs(5);
                }
            }
        }
        let Some(at) = server else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if !joined && now >= wait_until && last_hello.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1)) {
            last_hello = Some(now);
            let hello = Msg::Hello { room: cfg.room.clone(), name: cfg.name.clone(), game: 0 };
            let _ = socket.send_to(&hello.encode(), at);
        }
        if joined {
            if now.duration_since(last_send) >= Duration::from_millis(50) {
                last_send = now;
                let local = shared().local;
                if let Some(mut st) = local {
                    seq = seq.wrapping_add(1).max(1);
                    st.seq = seq;
                    let _ = socket.send_to(&Msg::State(st).encode(), at);
                }
            }
            if now.duration_since(last_ping) >= Duration::from_secs(2) {
                last_ping = now;
                let _ = socket.send_to(&Msg::Ping(start.elapsed().as_millis() as u64).encode(), at);
            }
            if now.duration_since(last_heard) > Duration::from_secs(proto::TIMEOUT_SECS) {
                log("multiplayer: nothing from the server for 10 s; joining again");
                joined = false;
                last_hello = None;
                let mut s = shared();
                s.status = Status::Lost;
                s.remotes.clear();
            }
        }
        // Everything that came in.
        loop {
            let (n, from) = match socket.recv_from(&mut buf) {
                Ok(got) => got,
                Err(_) => break,
            };
            if from != at {
                continue;
            }
            let Some(msg) = Msg::decode(&buf[..n]) else { continue };
            last_heard = Instant::now();
            match msg {
                Msg::Welcome { id, players } => {
                    if !joined {
                        log(&format!("multiplayer: joined room {} as player {id} ({players} in the room)", cfg.room));
                    }
                    joined = true;
                    let mut s = shared();
                    s.status = Status::Connected;
                    s.my_id = id;
                }
                Msg::Refused { reason } => {
                    log(&format!("multiplayer: refused: {reason}"));
                    if joined {
                        // The server forgot this player (it restarted): join again now.
                        joined = false;
                        last_hello = None;
                        shared().status = Status::Connecting;
                    } else {
                        shared().status = Status::Refused(reason);
                        wait_until = Instant::now() + Duration::from_secs(5);
                    }
                }
                Msg::Other(state) => {
                    let mut s = shared();
                    if state.id == s.my_id {
                        continue;
                    }
                    let r = s.remotes.entry(state.id).or_insert_with(|| Remote { name: format!("Player {}", state.id), state: None, heard: Instant::now() });
                    if r.state.is_none_or(|old| state.seq > old.seq || old.seq - state.seq > 1000) {
                        r.state = Some(state);
                    }
                    r.heard = Instant::now();
                }
                Msg::Roster(list) => {
                    let mut s = shared();
                    let me = s.my_id;
                    s.remotes.retain(|id, _| list.iter().any(|(l, _)| l == id));
                    for (id, name) in list {
                        if id == me {
                            continue;
                        }
                        let r = s.remotes.entry(id).or_insert_with(|| Remote { name: String::new(), state: None, heard: Instant::now() });
                        r.name = name;
                    }
                }
                Msg::Pong(t) => {
                    let ms = (start.elapsed().as_millis() as u64).saturating_sub(t);
                    shared().delay_ms = Some(ms.min(u64::from(u32::MAX)) as u32);
                }
                Msg::Ping(t) => {
                    let _ = socket.send_to(&Msg::Pong(t).encode(), at);
                }
                Msg::Hello { .. } | Msg::State(_) | Msg::Bye => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// In the game: this player's character out, the others drawn.

/// Another player's person in this game.
struct Avatar {
    person: Thing,
    model: u64,
    shown: V3,
}

static AVATARS: LazyLock<Mutex<HashMap<u16, Avatar>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Players whose person is being made (a job).
static MAKING: Mutex<Vec<u16>> = Mutex::new(Vec::new());
/// Who is drawn when a player's model isn't a person here (private security, as Kerosene's first guard).
const STAND_IN: &str = "s_m_x_aa_privatesecurityhigh_00";

/// Each script frame (not a job).
pub(crate) fn frame(me: Thing) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    // This player's character.
    let at = position(me);
    let vehicle = vehicle_of(me);
    let (vehicle_model, seat) = if is(vehicle) {
        let model = call(super::super::id::MODEL, &with(vehicle, &[]))[0];
        (model, super::seat_of(me, vehicle).clamp(-2, 15) as i8)
    } else {
        (0, -2)
    };
    let mut flags = 0;
    if yes(call(id::IS_DEAD, &with(me, &[]))) {
        flags |= proto::FLAG_DEAD;
    }
    if yes(call(super::super::id::IS_SHOOTING, &with(me, &[]))) {
        flags |= proto::FLAG_SHOOTING;
    }
    let state = State {
        id: 0,
        seq: 0,
        x: at.x,
        y: at.y,
        z: at.z,
        heading: heading(me),
        speed: float(call(super::super::id::SPEED, &with(me, &[]))),
        model: call(super::super::id::MODEL, &with(me, &[]))[0],
        vehicle: vehicle_model,
        seat,
        flags,
    };
    if [state.x, state.y, state.z, state.heading, state.speed].iter().all(|v| v.is_finite()) {
        shared().local = Some(state);
    }
    // The others.
    let remotes: Vec<(u16, State)> = shared().remotes.iter().filter_map(|(id, r)| r.state.map(|s| (*id, s))).collect();
    let mut avatars = AVATARS.lock().unwrap_or_else(|e| e.into_inner());
    // Gone players' people removed.
    let gone: Vec<u16> = avatars.keys().filter(|id| !remotes.iter().any(|r| r.0 == **id)).copied().collect();
    for id in gone {
        if let Some(a) = avatars.remove(&id) {
            super::delete(a.person);
        }
    }
    for (id, st) in remotes {
        match avatars.get_mut(&id) {
            Some(a) if !exists(a.person) || (a.model != st.model && st.model != 0) => {
                // Gone from the game, or they changed character: made again.
                super::delete(a.person);
                avatars.remove(&id);
            }
            Some(a) => {
                let target = v3(st.x, st.y, st.z);
                let d = ((target.x - a.shown.x).powi(2) + (target.y - a.shown.y).powi(2) + (target.z - a.shown.z).powi(2)).sqrt();
                let to = if d > 10.0 {
                    target
                } else {
                    let k = 0.35;
                    v3(a.shown.x + (target.x - a.shown.x) * k, a.shown.y + (target.y - a.shown.y) * k, a.shown.z + (target.z - a.shown.z) * k)
                };
                a.shown = to;
                let [p0, p1] = cells(to);
                call(id::SET_POSITION_EXACT, &with(a.person, &[p0, p1, b(false), b(false), b(false), f(-1.0)]));
                call(id::SET_HEADING, &with(a.person, &[f(st.heading)]));
            }
            None => {
                let mut making = MAKING.lock().unwrap_or_else(|e| e.into_inner());
                if !making.contains(&id) {
                    making.push(id);
                    JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::Avatar(id));
                }
            }
        }
    }
}

/// The job that makes another player's person.
pub(crate) fn make_avatar(player: u16) -> String {
    let done = |line: String| {
        MAKING.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| *p != player);
        line
    };
    let (name, st) = {
        let s = shared();
        match s.remotes.get(&player) {
            Some(r) => (r.name.clone(), r.state),
            None => return done(String::new()),
        }
    };
    let Some(st) = st else { return done(String::new()) };
    let model = if st.model != 0 && yes(call(id::IS_PERSON_MODEL, &[st.model])) { st.model } else { super::super::model_key(STAND_IN) };
    load_model(model, 6000);
    let at = v3(st.x, st.y, st.z);
    let made = make_person(model, at, st.heading);
    model_done(model);
    let person = match made {
        Ok(p) if exists(p) => p,
        Ok(_) => return done(format!("{name} couldn't be drawn")),
        Err(why) => return done(format!("{name} couldn't be drawn: {why}")),
    };
    // Kept, unhurt, deaf to the world (no fleeing or fighting of its own), never knocked over, and moved
    // only by us: frozen, without collision.
    call(id::KEEP, &with(person, &[b(true), b(true)]));
    super::super::set(super::super::id::INVINCIBLE, person, true);
    super::super::set(super::super::id::CAN_BE_HURT, person, false);
    super::super::set(super::super::id::CAN_RAGDOLL, person, false);
    call(BLOCK_EVENTS, &with(person, &[b(true)]));
    super::super::set(super::super::id::FREEZE, person, true);
    call(super::super::id::COLLISION, &with(person, &[b(false), b(false), b(false)]));
    AVATARS.lock().unwrap_or_else(|e| e.into_inner()).insert(player, Avatar { person, model: st.model, shown: at });
    done(format!("{name} is here"))
}

/// (person, bool): the person ignores the world's events (as Kerosene's bodyguards).
const BLOCK_EVENTS: u64 = 0x9268_240B_6075_56B2;

/// Every command number here (for the hook's check).
pub(crate) const IDS: [u64; 1] = [BLOCK_EVENTS];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_gets_the_default_port_when_it_has_none() {
        assert_eq!(with_port("example.com"), "example.com:7788");
        assert_eq!(with_port(" 1.2.3.4 "), "1.2.3.4:7788");
        assert_eq!(with_port("1.2.3.4:9000"), "1.2.3.4:9000");
        assert_eq!(with_port("[::1]:7788"), "[::1]:7788");
    }

    #[test]
    fn the_trainer_joins_and_hears_another_player_through_a_server_socket() {
        // A stand-in server on this machine: answers the hello, then passes on a state as another player's.
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let cfg = Config { server: server.local_addr().unwrap().to_string(), name: "Test".into(), room: "r".into() };
        ACTIVE.store(true, Ordering::Relaxed);
        std::thread::spawn(move || net_main(cfg));
        let mut buf = [0u8; 2048];
        let (n, trainer) = server.recv_from(&mut buf).unwrap();
        assert!(matches!(Msg::decode(&buf[..n]), Some(Msg::Hello { ref name, .. }) if name == "Test"));
        server.send_to(&Msg::Welcome { id: 1, players: 2 }.encode(), trainer).unwrap();
        server.send_to(&Msg::Roster(vec![(1, "Test".into()), (2, "Friend".into())]).encode(), trainer).unwrap();
        let other = State { id: 2, seq: 5, x: 10.0, y: 20.0, z: 3.0, ..State::default() };
        server.send_to(&Msg::Other(other).encode(), trainer).unwrap();
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until && where_is(2).is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(where_is(2), Some(v3(10.0, 20.0, 3.0)));
        assert_eq!(players().first().map(|p| p.1.clone()), Some("Friend".to_string()));
        assert!(summary().0.starts_with("Connected"));
        // Its own character goes out once the game gives one.
        shared().local = Some(State { x: 1.0, ..State::default() });
        let mut got = None;
        for _ in 0..20 {
            let (n, _) = server.recv_from(&mut buf).unwrap();
            if let Some(Msg::State(st)) = Msg::decode(&buf[..n]) {
                got = Some(st);
                break;
            }
        }
        assert_eq!(got.map(|s| s.x), Some(1.0));
    }
}
