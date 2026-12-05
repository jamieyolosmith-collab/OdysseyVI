//! OdysseyVI 1.1.3B46-B47: multiplayer, the trainer's side.
//!
//! Off unless the launcher sets a server (`VICTORY_MP_SERVER=host` or `host:port`, with
//! `VICTORY_MP_NAME` and `VICTORY_MP_ROOM`). Then a thread of ours talks to that server (and nothing else)
//! over UDP ([`proto`]): it joins the room, sends this player's character 20 times a second, and keeps the
//! latest of everyone else's. Each script frame ([`frame`]) hands it this player's character, and draws
//! each other player as a person of their model where they are: made once (a job), then moved there every
//! frame, smoothly when near, at once when far.
//!
//! 1.1.3B47: on foot, another player's person walks, runs or sprints after where they are (the game's own
//! "go straight to" task, re-aimed five times a second); in a vehicle, a vehicle of their model is made with
//! their person at the wheel and driven by the velocity it's given (theirs, plus a pull to where it should
//! be), with their tilt; a passenger sits in their driver's vehicle, or in this player's own when they ride
//! with them. Nothing of the game's own online services is used.

#[path = "mp_proto.rs"]
#[allow(dead_code)] // the server's side of it too
pub(crate) mod proto;

use std::collections::HashMap;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use proto::{Msg, State};

use super::super::{Thing, V3, b, call, cells, f, i, is, log, position, v3, vehicle_of, with, yes};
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
// In the game: this player's character out, the others drawn (1.1.3B47: walking and driving).

/// Another player's person (and their vehicle) in this game.
struct Avatar {
    person: Thing,
    model: u64,
    /// The vehicle made for them while they drive one, and its model.
    vehicle: Thing,
    vehicle_model: u64,
    /// When their walk was last pointed on, and whether they're walking.
    steered: Option<Instant>,
    walking: bool,
}

static AVATARS: LazyLock<Mutex<HashMap<u16, Avatar>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Players whose person, or vehicle, is being made (a job).
static MAKING: Mutex<Vec<u16>> = Mutex::new(Vec::new());
static MAKING_VEHICLE: Mutex<Vec<u16>> = Mutex::new(Vec::new());
/// Who is drawn when a player's model isn't a person here (private security, as Kerosene's first guard).
const STAND_IN: &str = "s_m_x_aa_privatesecurityhigh_00";

/// (person, x, y, z, move speed, time limit, 0, 0, stop distance, 0.0, 0): walk or run straight there
/// (as Kerosene's lab drives a made person: 1 walk, 2 run, 3 sprint).
const WALK_TO: u64 = 0xB0E1_9074_2894_A84B;
/// (person, bool): the person ignores the world's events (as Kerosene's bodyguards).
const BLOCK_EVENTS: u64 = 0x9268_240B_6075_56B2;

/// Every command number here (for the hook's check).
pub(crate) const IDS: [u64; 2] = [BLOCK_EVENTS, WALK_TO];

/// This player's last position and velocity (worked out from how far they went: the game has no command
/// for it in the community's lists).
static MOTION: Mutex<Option<(Instant, V3, V3)>> = Mutex::new(None);

fn length(v: V3) -> f32 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

fn minus(a: V3, b: V3) -> V3 {
    v3(a.x - b.x, a.y - b.y, a.z - b.z)
}

/// `a` plus `b` times `k`.
fn plus(a: V3, b: V3, k: f32) -> V3 {
    v3(a.x + b.x * k, a.y + b.y * k, a.z + b.z * k)
}

/// The velocity from the last position: smoothed; nothing after a jump (a teleport) or a long gap.
pub(crate) fn velocity(last: Option<(f32, V3, V3)>, at: V3) -> V3 {
    let Some((dt, before, vel)) = last else { return V3::default() };
    if !(0.001..=0.5).contains(&dt) {
        return V3::default();
    }
    let step = minus(at, before);
    if length(step) > 30.0 {
        return V3::default();
    }
    let raw = v3(step.x / dt, step.y / dt, step.z / dt);
    v3(vel.x * 0.6 + raw.x * 0.4, vel.y * 0.6 + raw.y * 0.4, vel.z * 0.6 + raw.z * 0.4)
}

/// The pace a walk is given for a speed in metres a second: walk, run, sprint.
pub(crate) fn pace(speed: f32) -> f32 {
    if speed < 2.6 {
        1.0
    } else if speed < 5.5 {
        2.0
    } else {
        3.0
    }
}

/// How the velocity a vehicle is given closes the gap to where it should be (per metre off, a second).
const CATCH_UP: f32 = 2.0;
/// Further off than this, a person or vehicle is put there at once.
const SNAP_ON_FOOT: f32 = 12.0;
const SNAP_DRIVING: f32 = 15.0;

/// The velocity to give another player's vehicle: theirs, plus a pull towards where it should be (at most
/// 15 m/s more).
pub(crate) fn drive_velocity(theirs: V3, off: V3) -> V3 {
    let mut pull = v3(off.x * CATCH_UP, off.y * CATCH_UP, off.z * CATCH_UP);
    let n = length(pull);
    if n > 15.0 {
        pull = v3(pull.x * 15.0 / n, pull.y * 15.0 / n, pull.z * 15.0 / n);
    }
    plus(theirs, pull, 1.0)
}

fn put_exact(t: Thing, at: V3) {
    let [p0, p1] = cells(at);
    call(id::SET_POSITION_EXACT, &with(t, &[p0, p1, b(false), b(false), b(false), f(-1.0)]));
}

fn set_velocity(t: Thing, v: V3) {
    let [p0, p1] = cells(v);
    call(super::super::id::SET_VELOCITY, &with(t, &[p0, p1]));
}

fn set_rotation(t: Thing, st: &State) {
    let [p0, p1] = cells(v3(st.pitch, st.roll, st.yaw));
    call(super::super::id::SET_ROTATION, &with(t, &[p0, p1, i(2), b(true)]));
}

/// Each script frame (not a job).
pub(crate) fn frame(me: Thing) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let now = Instant::now();
    // This player's character, or their vehicle's place and tilt when in one.
    let my_vehicle = vehicle_of(me);
    let driving = is(my_vehicle);
    let body = if driving { my_vehicle } else { me };
    let at = position(body);
    let (my_vehicle_model, seat) = if driving {
        (call(super::super::id::MODEL, &with(my_vehicle, &[]))[0], super::seat_of(me, my_vehicle).clamp(-2, 15) as i8)
    } else {
        (0, -2)
    };
    let rot = if driving { super::super::from_cells(&call(super::super::id::ROTATION, &with(my_vehicle, &[i(2)]))) } else { V3::default() };
    let vel = {
        let mut motion = MOTION.lock().unwrap_or_else(|e| e.into_inner());
        let vel = velocity(motion.map(|(t, p, v)| (now.duration_since(t).as_secs_f32(), p, v)), at);
        *motion = Some((now, at, vel));
        vel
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
        heading: heading(body),
        speed: length(vel),
        vx: vel.x,
        vy: vel.y,
        vz: vel.z,
        pitch: rot.x,
        roll: rot.y,
        yaw: rot.z,
        model: call(super::super::id::MODEL, &with(me, &[]))[0],
        vehicle: my_vehicle_model,
        seat,
        flags,
    };
    let numbers = [state.x, state.y, state.z, state.heading, state.speed, state.vx, state.vy, state.vz, state.pitch, state.roll, state.yaw];
    if numbers.iter().all(|v| v.is_finite()) {
        shared().local = Some(state);
    }

    // The others: their latest state, and how old it is (capped: a silent player isn't flung away).
    let remotes: Vec<(u16, State, f32)> = shared()
        .remotes
        .iter()
        .filter_map(|(id, r)| r.state.map(|s| (*id, s, now.duration_since(r.heard).as_secs_f32().min(0.5))))
        .collect();
    let mut avatars = AVATARS.lock().unwrap_or_else(|e| e.into_inner());
    // Gone players' people and vehicles removed.
    let gone: Vec<u16> = avatars.keys().filter(|id| !remotes.iter().any(|r| r.0 == **id)).copied().collect();
    for id in gone {
        if let Some(a) = avatars.remove(&id) {
            super::delete(a.person);
            super::delete(a.vehicle);
        }
    }
    // The vehicles other players drive here (a passenger rides in their driver's).
    let driven: Vec<(Thing, u64)> = avatars.values().filter(|a| exists(a.vehicle)).map(|a| (a.vehicle, a.vehicle_model)).collect();
    for (id, st, age) in remotes {
        let Some(a) = avatars.get_mut(&id) else {
            let mut making = MAKING.lock().unwrap_or_else(|e| e.into_inner());
            if !making.contains(&id) {
                making.push(id);
                JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::Avatar(id));
            }
            continue;
        };
        if !exists(a.person) || (a.model != st.model && st.model != 0) {
            // Gone from the game, or they changed character: made again.
            super::delete(a.person);
            super::delete(a.vehicle);
            avatars.remove(&id);
            continue;
        }
        // Where they are now: their last place, moved on by their velocity for the time since.
        let should = plus(v3(st.x, st.y, st.z), v3(st.vx, st.vy, st.vz), age);
        if st.vehicle != 0 {
            ride(a, id, &st, should, &driven, (my_vehicle, my_vehicle_model));
        } else {
            walk(a, &st, should, now);
        }
    }
}

/// A player in a vehicle: as a passenger in their driver's (another player's, or this player's own), or
/// driving their own, which is moved by the velocity it's given so its wheels turn and it leans.
fn ride(a: &mut Avatar, player: u16, st: &State, should: V3, driven: &[(Thing, u64)], mine: (Thing, u64)) {
    let near = |v: Thing| length(minus(position(v), should)) < 8.0;
    let passenger_in = if st.seat != -1 {
        driven
            .iter()
            .chain(std::iter::once(&mine))
            .find(|(v, model)| is(*v) && *v != a.vehicle && *model == st.vehicle && near(*v))
            .map(|(v, _)| *v)
    } else {
        None
    };
    if let Some(v) = passenger_in {
        if is(a.vehicle) {
            super::delete(a.vehicle);
            a.vehicle = [0, 0];
        }
        if vehicle_of(a.person) != v {
            call(super::super::id::INTO_VEHICLE, &[a.person[0], a.person[1], v[0], v[1], i(i32::from(st.seat))]);
        }
        return;
    }
    if !exists(a.vehicle) || a.vehicle_model != st.vehicle {
        if exists(a.vehicle) {
            super::delete(a.vehicle);
        }
        a.vehicle = [0, 0];
        // Theirs is made (a job); meanwhile their person waits where they are.
        put_exact(a.person, should);
        let mut making = MAKING_VEHICLE.lock().unwrap_or_else(|e| e.into_inner());
        if !making.contains(&player) {
            making.push(player);
            JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::AvatarVehicle(player));
        }
        return;
    }
    let v = a.vehicle;
    if vehicle_of(a.person) != v {
        call(super::super::id::INTO_VEHICLE, &[a.person[0], a.person[1], v[0], v[1], i(-1)]);
    }
    let off = minus(should, position(v));
    if length(off) > SNAP_DRIVING {
        put_exact(v, should);
        set_rotation(v, st);
        set_velocity(v, v3(st.vx, st.vy, st.vz));
    } else {
        set_rotation(v, st);
        set_velocity(v, drive_velocity(v3(st.vx, st.vy, st.vz), off));
    }
}

/// A player on foot: their person walks, runs or sprints to where they are (a little ahead, the way they
/// go), pointed on five times a second; stands and turns their way when they stop; put there at once when
/// far.
fn walk(a: &mut Avatar, st: &State, should: V3, now: Instant) {
    if exists(a.vehicle) {
        // They got out.
        super::delete(a.vehicle);
        a.vehicle = [0, 0];
    }
    if is(vehicle_of(a.person)) {
        put_exact(a.person, should);
        return;
    }
    let off = length(minus(should, position(a.person)));
    if off > SNAP_ON_FOOT {
        put_exact(a.person, should);
        call(id::SET_HEADING, &with(a.person, &[f(st.heading)]));
        a.walking = false;
        return;
    }
    if st.speed > 0.4 || off > 1.2 {
        if a.steered.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(200)) {
            a.steered = Some(now);
            let to = plus(should, v3(st.vx, st.vy, st.vz), 0.4);
            let args = with(a.person, &[f(to.x), f(to.y), f(to.z), f(pace(st.speed.max(off))), 20_000, 0, 0, f(0.5), f(0.0), 0]);
            call(WALK_TO, &args);
            a.walking = true;
        }
    } else if a.walking {
        call(id::CLEAR_TASKS, &with(a.person, &[b(true), b(false)]));
        call(id::SET_HEADING, &with(a.person, &[f(st.heading)]));
        a.walking = false;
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
    // Kept, unhurt, deaf to the world (no fleeing or fighting of its own) and never knocked over; it walks
    // on the ground like anyone (1.1.3B47: no longer frozen).
    call(id::KEEP, &with(person, &[b(true), b(true)]));
    super::super::set(super::super::id::INVINCIBLE, person, true);
    super::super::set(super::super::id::CAN_BE_HURT, person, false);
    super::super::set(super::super::id::CAN_RAGDOLL, person, false);
    call(BLOCK_EVENTS, &with(person, &[b(true)]));
    let avatar = Avatar { person, model: st.model, vehicle: [0, 0], vehicle_model: 0, steered: None, walking: false };
    AVATARS.lock().unwrap_or_else(|e| e.into_inner()).insert(player, avatar);
    done(format!("{name} is here"))
}

/// The job that makes the vehicle another player drives, and puts their person in its driver's seat.
pub(crate) fn make_avatar_vehicle(player: u16) -> String {
    let done = |line: String| {
        MAKING_VEHICLE.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| *p != player);
        line
    };
    let Some(st) = shared().remotes.get(&player).and_then(|r| r.state) else { return done(String::new()) };
    if st.vehicle == 0 {
        return done(String::new());
    }
    load_model(st.vehicle, 6000);
    let made = super::make_vehicle(st.vehicle, v3(st.x, st.y, st.z), st.heading);
    model_done(st.vehicle);
    let v = match made {
        Ok(v) if exists(v) => v,
        Ok(_) => return done(String::new()),
        Err(why) => {
            log(&format!("multiplayer: player {player}'s vehicle couldn't be made: {why}"));
            return done(String::new());
        }
    };
    call(id::KEEP, &with(v, &[b(true), b(true)]));
    super::super::set(super::super::id::INVINCIBLE, v, true);
    super::super::set(super::super::id::CAN_BE_HURT, v, false);
    call(super::super::id::ENGINE_ON, &with(v, &[b(true), b(true), b(false)]));
    let mut avatars = AVATARS.lock().unwrap_or_else(|e| e.into_inner());
    match avatars.get_mut(&player) {
        Some(a) if exists(a.person) => {
            if exists(a.vehicle) {
                super::delete(a.vehicle);
            }
            a.vehicle = v;
            a.vehicle_model = st.vehicle;
            call(super::super::id::INTO_VEHICLE, &[a.person[0], a.person[1], v[0], v[1], i(-1)]);
        }
        _ => {
            super::delete(v);
        }
    }
    done(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocity_comes_from_the_way_travelled_and_ignores_teleports() {
        assert_eq!(velocity(None, v3(1.0, 2.0, 3.0)), V3::default());
        // 1 m east in 0.1 s, from standing: 40% of 10 m/s the first time.
        let v = velocity(Some((0.1, v3(0.0, 0.0, 0.0), V3::default())), v3(1.0, 0.0, 0.0));
        assert!((v.x - 4.0).abs() < 1e-4 && v.y == 0.0);
        assert_eq!(velocity(Some((0.1, v3(0.0, 0.0, 0.0), v)), v3(500.0, 0.0, 0.0)), V3::default());
        assert_eq!(velocity(Some((2.0, v3(0.0, 0.0, 0.0), v)), v3(1.0, 0.0, 0.0)), V3::default());
    }

    #[test]
    fn walking_pace_and_driving_pull() {
        assert_eq!((pace(0.5), pace(4.0), pace(7.0)), (1.0, 2.0, 3.0));
        // On the spot: their velocity alone; off by a metre: pulled 2 m/s that way; far off: at most 15 m/s.
        assert_eq!(drive_velocity(v3(10.0, 0.0, 0.0), V3::default()), v3(10.0, 0.0, 0.0));
        assert_eq!(drive_velocity(v3(10.0, 0.0, 0.0), v3(0.0, 1.0, 0.0)), v3(10.0, 2.0, 0.0));
        let far = drive_velocity(V3::default(), v3(0.0, 0.0, 100.0));
        assert!((length(far) - 15.0).abs() < 1e-3);
    }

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
