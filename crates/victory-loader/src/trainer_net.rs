//! OdysseyVI 1.1.3B46-B47: multiplayer, the trainer's side.
//!
//! Off unless the launcher sets a server (`VICTORY_MP_SERVER=host` or `host:port`, picked from its server
//! list, and `VICTORY_MP_NAME`, the launcher profile's name). Then a thread of ours talks to that server
//! (and nothing else) over UDP ([`proto`]): it joins (1.1.3B52: one game of up to 32 a server), sends this player's character 20 times a second, and keeps the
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
// OdysseyVI 1.1.3B55: moves, hits, aiming, wrecks, animations, bodyguards and markers shared.
#[path = "trainer_sync.rs"]
pub(crate) mod sync;
// 1.1.3B60: the shared world (others' traffic, people and police drawn here).
#[path = "trainer_world.rs"]
pub(crate) mod world;

#[path = "trainer_voice.rs"]
pub(crate) mod voice;
// OdysseyVI 1.1.3B66: what a player looks like, shared with the others (the wardrobe as item ids).
#[path = "trainer_appearance.rs"]
pub(crate) mod appearance;

use std::collections::HashMap;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use proto::{Event, Msg, State, What};
use std::collections::VecDeque;

use super::super::{Thing, V3, b, call, cells, f, i, is, log, position, v3, vehicle_of, with, yes};
use super::{JOBS, Job, exists, heading, id, load_model, make_person, model_done};

/// The settings, from the launcher.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Config {
    pub server: String,
    pub name: String,
    /// 1.1.3B59: the server's password (the launcher's, for that server), and this install's own key.
    pub password: String,
    pub key: [u8; 16],
}

/// 1.1.3B59: this install's multiplayer key: made once (random) and kept in the engine's data folder, so the
/// server knows the player whatever name they use (bans and the whitelist by it, like FiveM's license).
fn my_key() -> [u8; 16] {
    let dir = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("victory").join("data")).unwrap_or_else(super::super::super::out_dir);
    let file = dir.join("multiplayer-key.txt");
    if let Ok(text) = std::fs::read_to_string(&file) {
        if let Some(k) = parse_key(text.trim()) {
            return k;
        }
    }
    let k = fresh_key();
    let _ = std::fs::create_dir_all(&dir);
    let hex: String = k.iter().map(|b| format!("{b:02x}")).collect();
    if let Err(e) = std::fs::write(&file, format!("{hex}\n")) {
        log(&format!("multiplayer: couldn't keep this install's key in {}: {e}", file.display()));
    }
    k
}

pub(crate) fn parse_key(hex: &str) -> Option<[u8; 16]> {
    if hex.len() != 32 {
        return None;
    }
    let mut k = [0u8; 16];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    (k != [0; 16]).then_some(k)
}

fn fresh_key() -> [u8; 16] {
    use std::hash::{BuildHasher, RandomState};
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let a = RandomState::new().hash_one((t, std::process::id(), 1u8));
    let b = RandomState::new().hash_one((t, std::process::id(), 2u8, a));
    let mut k = [0u8; 16];
    k[..8].copy_from_slice(&a.to_le_bytes());
    k[8..].copy_from_slice(&b.to_le_bytes());
    k
}

/// The server's address with its port (the default one if none is given).
pub(crate) fn with_port(server: &str) -> String {
    proto::endpoint(server)
}

fn config() -> Option<Config> {
    let server = std::env::var("VICTORY_MP_SERVER").ok().filter(|s| !s.trim().is_empty())?;
    let name = std::env::var("VICTORY_MP_NAME").map(|n| proto::clean(&n)).ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "Player".into());
    let password = std::env::var("VICTORY_MP_PASSWORD").map(|p| proto::clean(&p)).unwrap_or_default();
    Some(Config { server: with_port(&server), name, password, key: my_key() })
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
    /// States received (1.1.3B49: for the updates-a-second shown and logged).
    updates: u32,
    /// 1.1.3B51: the last second of their states, each with when it came, for drawing them smoothly a
    /// moment behind (between two real states rather than guessing ahead of the last).
    history: VecDeque<(Instant, State)>,
    /// 1.1.3B51: the last of their room events used (each comes three times).
    last_event: u32,
    /// 1.1.3B57: their clock against this one, and how steadily their states come.
    timing: Timing,
}

impl Remote {
    fn new(name: String) -> Remote {
        Remote { name, state: None, heard: Instant::now(), updates: 0, history: VecDeque::new(), last_event: 0, timing: Timing::default() }
    }
}

/// 1.1.3B57: another player's states placed by when they were taken (their clock, matched to this one)
/// rather than when they came, so a late datagram doesn't make them stutter; and how far behind to draw them,
/// from how often and how unevenly their states come.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Timing {
    /// Their last clock reading (as sent) and the same unwrapped, in ms.
    last: Option<(u32, f64)>,
    /// This clock minus theirs: the smallest seen (the quickest trip), creeping up 2 ms a second so a drift
    /// or a new route is followed; and when it was last set (this clock, ms).
    offset: Option<(f64, f64)>,
    /// The last state's place on this clock (ms), so states stay in order.
    placed: f64,
    /// Averages, in ms: between their states, how late they come (past the quickest), and how much that
    /// varies.
    interval: f64,
    late: f64,
    spread: f64,
    /// States placed, and gaps between them measured.
    states: u32,
    gaps: u32,
}

impl Timing {
    /// Where on this clock (ms) a state taken at `theirs` (their clock) belongs, it having come at `ours`.
    pub(crate) fn place(&mut self, theirs: u32, ours: f64) -> f64 {
        let t = match self.last {
            Some((raw, total)) => total + f64::from(theirs.wrapping_sub(raw) as i32),
            None => f64::from(theirs),
        };
        let step = self.last.map(|(_, total)| t - total);
        self.last = Some((theirs, t));
        let raw_offset = ours - t;
        let offset = match self.offset {
            Some((o, at)) => raw_offset.min(o + (ours - at).max(0.0) * 0.002),
            None => raw_offset,
        };
        self.offset = Some((offset, ours));
        let placed = (t + offset).min(ours).max(self.placed + 1.0);
        let late = (ours - placed).max(0.0);
        let blend = |first: bool, avg: f64, v: f64| if first { v } else { avg * 0.9 + v * 0.1 };
        self.spread = blend(self.states == 0, self.spread, (late - self.late).abs());
        self.late = blend(self.states == 0, self.late, late);
        self.states = self.states.saturating_add(1);
        if let Some(step) = step.filter(|s| *s > 0.0 && *s < 2000.0) {
            self.interval = blend(self.gaps == 0, self.interval, step);
            self.gaps = self.gaps.saturating_add(1);
        }
        self.placed = placed;
        placed
    }

    /// How far behind to draw them: one gap between states, plus how late they come and twice how much that
    /// varies, kept between 60 and 350 ms (120 ms until known).
    pub(crate) fn delay(&self) -> Duration {
        if self.gaps == 0 {
            return BEHIND;
        }
        let ms = (self.interval + self.late + 2.0 * self.spread) * 1.1;
        Duration::from_secs_f64(ms.clamp(60.0, 350.0) / 1000.0)
    }
}

/// This trainer's own clock for the states it sends (1.1.3B57).
static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);

fn clock_ms() -> u32 {
    CLOCK.elapsed().as_millis() as u32
}

/// A thing another player spawned, to be made here (1.1.3B51).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spawned {
    pub player: u16,
    pub kind: u8,
    pub model: u64,
    pub at: V3,
    pub heading: f32,
}

#[derive(Default)]
struct Shared {
    status: Status,
    config: Option<Config>,
    my_id: u16,
    delay_ms: Option<u32>,
    local: Option<State>,
    remotes: HashMap<u16, Remote>,
    /// States sent (1.1.3B49).
    sent: u32,
    /// 1.1.3B51: room events this player has to send (chat lines, spawns), and other players' spawns
    /// and clears to carry out here.
    outbox: Vec<What>,
    /// 1.1.3B60: this player's world things to send.
    world_out: Vec<Msg>,
    /// 1.1.3B66: state bags this player's game has to send (a key of their own and its value).
    bags_out: Vec<Msg>,
    spawns: VecDeque<Spawned>,
    unspawns: Vec<u16>,
    /// 1.1.3B59: each player's delay to the server (ms), from the server.
    pings: HashMap<u16, u16>,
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
    log(&format!("multiplayer: {} on {}", cfg.name, cfg.server));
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

/// For the menu: status, this player's name, and the server.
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
    let (name, server) = s.config.as_ref().map_or((String::new(), String::new()), |c| (c.name.clone(), c.server.clone()));
    (status, name, server)
}

/// For the menu: the other players (number, name, where they are, if known).
pub(crate) fn players() -> Vec<(u16, String, Option<V3>)> {
    let s = shared();
    let mut out: Vec<(u16, String, Option<V3>)> =
        s.remotes.iter().map(|(id, r)| (*id, r.name.clone(), r.state.map(|st| v3(st.x, st.y, st.z)))).collect();
    out.sort_by_key(|p| p.0);
    out
}

/// Whether the room shares one time of day and weather (the menu's switch; on to start with).
static SHARE_WORLD: AtomicBool = AtomicBool::new(true);

pub(crate) fn share_world() -> bool {
    SHARE_WORLD.load(Ordering::Relaxed)
}

pub(crate) fn flip_share_world() -> bool {
    !SHARE_WORLD.fetch_xor(true, Ordering::Relaxed)
}

/// The player whose clock and weather the room follows: the one who joined first (the lowest number).
fn host_of(me: u16, others: impl Iterator<Item = u16>) -> u16 {
    others.chain(std::iter::once(me)).filter(|&n| n != 0).min().unwrap_or(0)
}

/// For the menu: who sets the time and weather.
pub(crate) fn world_host() -> String {
    let s = shared();
    if s.my_id == 0 {
        return "—".into();
    }
    let host = host_of(s.my_id, s.remotes.keys().copied());
    if host == s.my_id {
        "You (first to join)".into()
    } else {
        s.remotes.get(&host).map_or_else(|| format!("Player {host}"), |r| r.name.clone())
    }
}

/// For the menu: states sent, and each other player's received so far.
pub(crate) fn counts() -> (u32, Vec<(u16, u32)>) {
    let s = shared();
    (s.sent, s.remotes.iter().map(|(id, r)| (*id, r.updates)).collect())
}

/// How much of each player's past is kept, and how far behind them they're drawn.
const HISTORY: Duration = Duration::from_secs(1);
pub(crate) const BEHIND: Duration = Duration::from_millis(120);

/// Another player's room event (1.1.3B51): used once (its copies are dropped), then shown or queued.
fn take_event(e: Event) {
    let mut s = shared();
    if e.from == 0 {
        // 1.1.3B58: from the server itself (its admins on OdzAdmin): an announcement, a message to this
        // player, a warning or the message of the day, in the chat.
        drop(s);
        if let What::Ping { kind: proto::PING_WAYPOINT, x, y, z } = e.what {
            if [x, y, z].iter().all(|n| n.is_finite()) {
                sync::marker(0, "Race finish", proto::PING_WAYPOINT, v3(x, y, z));
            }
            return;
        }
        if let What::Chat(text) = e.what {
            let mut last = SERVER_SAID.lock().unwrap_or_else(|e| e.into_inner());
            if e.n <= *last && *last - e.n < 1000 {
                return;
            }
            *last = e.n;
            drop(last);
            log(&format!("multiplayer: the server says: {text}"));
            victory_core::chat::push("Server", &text, false);
        }
        return;
    }
    if e.from == s.my_id {
        return;
    }
    let r = s.remotes.entry(e.from).or_insert_with(|| Remote::new(format!("Player {}", e.from)));
    if e.n <= r.last_event && r.last_event - e.n < 1000 {
        return;
    }
    r.last_event = e.n;
    let name = if r.name.is_empty() { format!("Player {}", e.from) } else { r.name.clone() };
    match e.what {
        What::Chat(text) => {
            drop(s);
            log(&format!("multiplayer chat: {name}: {text}"));
            victory_core::chat::push(&name, &text, false);
        }
        What::Spawn { kind, model, x, y, z, heading } => {
            if SHARE_SPAWNS.load(Ordering::Relaxed) && s.spawns.len() < 32 {
                s.spawns.push_back(Spawned { player: e.from, kind, model, at: v3(x, y, z), heading });
            }
        }
        What::Unspawn => s.unspawns.push(e.from),
        What::Hit { target, amount } => {
            if target == s.my_id {
                drop(s);
                sync::hit_taken(e.from, amount);
            }
        }
        // 1.1.3B60: one of this player's world things killed or wrecked by another: done here too.
        What::WorldHit { owner, id, kind } => {
            if owner == s.my_id {
                drop(s);
                world::hit(id, kind);
            }
            return;
        }
        // 1.1.3B61: a grenade, molotov, sticky bomb or rocket of theirs: thrown or fired here on the same arc.
        throw @ What::Throw { .. } => {
            drop(s);
            sync::throw_came(e.from, throw);
            return;
        }
        What::Ping { kind, x, y, z } => {
            drop(s);
            sync::marker(e.from, &name, kind, v3(x, y, z));
            log(&format!("multiplayer: {name} {}", if kind == proto::PING_WAYPOINT { "shared their waypoint" } else { "pinged" }));
        }
        // 1.1.3B65: a script's own event from their game: to this game's scripts (and the chat, until the
        // client-side scripts are in).
        What::Custom { kind, text } => {
            drop(s);
            log(&format!("multiplayer: {name} sent a script event ({kind}): {text}"));
        }
    }
}

/// 1.1.3B59: admins' commands for this player (what, where), carried out in the game's frame.
static ADMIN_ORDERS: Mutex<Vec<(u8, V3)>> = Mutex::new(Vec::new());
/// 1.1.3B65: the state bags heard from the others: (player, scope, world thing id or 0, key) -> value.
/// A map is made on first use: `HashMap::new` is not something a static may call.
static BAGS: Mutex<Option<std::collections::HashMap<(u16, u8, u16, String), String>>> = Mutex::new(None);

/// 1.1.3B66: a bag of this player's for the server to keep and pass on.
pub(crate) fn send_bag(key: &str, value: &str) {
    if !ACTIVE.load(Ordering::Relaxed) || value.is_empty() {
        return;
    }
    let mut s = shared();
    if s.bags_out.len() >= 8 {
        return;
    }
    s.bags_out.push(Msg::Data { from: 0, scope: proto::DATA_PLAYER, ent: 0, key: key.to_string(), value: value.to_string() });
}

/// 1.1.3B66: the last value another player set for a bag of their own.
fn bag_of(player: u16, key: &str) -> Option<String> {
    let bags = BAGS.lock().unwrap_or_else(|e| e.into_inner());
    bags.as_ref()?.get(&(player, proto::DATA_PLAYER, 0, key.to_string())).cloned()
}

/// 1.1.3B67: the livery last put on each player's vehicle here (the vehicle it was put on, and the livery).
static LOOK_APPLIED: Mutex<Option<std::collections::HashMap<u16, (Thing, i32)>>> = Mutex::new(None);

/// 1.1.3B67: another player's chosen livery put on their vehicle here, once for each change.
fn apply_looks(avatars: &HashMap<u16, Avatar>) {
    let mut applied = LOOK_APPLIED.lock().unwrap_or_else(|e| e.into_inner());
    let applied = applied.get_or_insert_with(std::collections::HashMap::new);
    for (id, a) in avatars.iter() {
        let vehicle = a.vehicle;
        if !exists(vehicle) {
            continue;
        }
        let Some(value) = bag_of(*id, appearance::LOOK_KEY) else { continue };
        let Some(livery) = appearance::decode_look(&value).livery else { continue };
        if applied.get(id).is_some_and(|(v, l)| *v == vehicle && *l == livery) {
            continue;
        }
        if yes(call(appearance::id::SET_VEHICLE_LIVERY, &with(vehicle, &[i(livery)]))) {
            applied.insert(*id, (vehicle, livery));
        }
    }
}

/// 1.1.3B66: how many pieces another player says they're wearing.
fn worn_count(player: u16) -> Option<usize> {
    let n = appearance::decode(&bag_of(player, appearance::BAG_KEY)?).len();
    (n > 0).then_some(n)
}

/// 1.1.3B66: this player's worn wardrobe sent as a bag when it changes (the wardrobe page keeps a copy, so
/// this costs nothing when nothing has changed since the last send).
fn send_worn(now: Instant) {
    static LAST: Mutex<Option<(Instant, Vec<u32>)>> = Mutex::new(None);
    let Some(w) = super::story::wardrobe() else { return };
    let mut worn: Vec<u32> = w.pieces.iter().filter(|p| p.worn).map(|p| p.item).collect();
    worn.sort_unstable();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((then, was)) = last.as_ref() {
        if *was == worn && now.duration_since(*then) < Duration::from_secs(30) {
            return;
        }
        if now.duration_since(*then) < Duration::from_secs(2) {
            return;
        }
    }
    *last = Some((now, worn.clone()));
    drop(last);
    send_bag(appearance::BAG_KEY, &appearance::encode(&worn));
}

/// 1.1.3B59: the scoreboard's rows: this player first, then the others by number (number, name, delay ms,
/// whether it's this player).
pub(crate) fn scoreboard() -> Vec<(u16, String, Option<u16>, bool)> {
    let s = shared();
    if s.status != Status::Connected {
        return Vec::new();
    }
    let me_name = s.config.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    let mut rows = vec![(s.my_id, me_name, s.pings.get(&s.my_id).copied(), true)];
    let mut others: Vec<(u16, String, Option<u16>, bool)> = s
        .remotes
        .iter()
        .map(|(id, r)| (*id, if r.name.is_empty() { format!("Player {id}") } else { r.name.clone() }, s.pings.get(id).copied(), false))
        .collect();
    others.sort_by_key(|r| r.0);
    rows.extend(others);
    rows
}

/// 1.1.3B58: the last of the server's own lines shown (each comes three times).
static SERVER_SAID: Mutex<u32> = Mutex::new(0);

/// 1.1.3B58: whether a refusal means stay out until this player connects again by hand (kicked or banned by
/// an admin), rather than join again by itself.
pub(crate) fn put_off(reason: &str) -> bool {
    reason.starts_with("Kicked") || reason.starts_with("Banned")
}

/// Says a chat line or anything else to the room (1.1.3B51), when in one.
fn send_event(what: What) {
    if ACTIVE.load(Ordering::Relaxed) {
        let mut s = shared();
        if s.outbox.len() < 32 {
            s.outbox.push(what);
        }
    }
}

/// Whether what the others spawn is made here too, and what this player spawns is told to them (the menu's
/// switch; on to start with).
static SHARE_SPAWNS: AtomicBool = AtomicBool::new(true);

pub(crate) fn share_spawns() -> bool {
    SHARE_SPAWNS.load(Ordering::Relaxed)
}

pub(crate) fn flip_share_spawns() -> bool {
    !SHARE_SPAWNS.fetch_xor(true, Ordering::Relaxed)
}

/// This player spawned something with the trainer: the room is told, with where it is.
pub(crate) fn tell_spawn(kind: u8, model: u64, at: V3, heading: f32) {
    if share_spawns() {
        send_event(What::Spawn { kind, model, x: at.x, y: at.y, z: at.z, heading });
    }
}

/// This player removed what they spawned: the room removes its copies.
pub(crate) fn tell_unspawn() {
    if share_spawns() {
        send_event(What::Unspawn);
    }
}

/// A vehicle the game's spawner just made for this player (its model): found near them over the next
/// frames, then the room is told where it is.
static SPAWNED_VEHICLE: Mutex<Option<(u64, u8)>> = Mutex::new(None);

pub(crate) fn vehicle_spawned(model: u64) {
    if ACTIVE.load(Ordering::Relaxed) && share_spawns() {
        *SPAWNED_VEHICLE.lock().unwrap_or_else(|e| e.into_inner()) = Some((model, 90));
    }
}

/// Where another player is, if known (for "go to them").
pub(crate) fn where_is(player: u16) -> Option<V3> {
    let s = shared();
    s.remotes.get(&player).and_then(|r| r.state).map(|st| v3(st.x, st.y, st.z))
}

fn net_main(cfg: Config) {
    let start = Instant::now();
    let mut server: Option<(SocketAddr, UdpSocket)> = None;
    let mut joined = false;
    // 1.1.3B58: kicked or banned: no joining again until this player reconnects.
    let mut put_out = false;
    let mut seq: u32 = 0;
    let (mut last_hello, mut last_send, mut last_ping, mut last_heard) = (None::<Instant>, Instant::now(), Instant::now(), Instant::now());
    let mut wait_until = Instant::now();
    let mut buf = [0u8; 2048];
    // 1.1.3B51: this player's room events so far, and copies waiting to be sent again.
    let mut event_n: u32 = 0;
    let mut resend: Vec<(Instant, Vec<u8>)> = Vec::new();
    // 1.1.3B61: voice on while joined; this player's voice pieces counted.
    let (mut voice_on, mut voice_seq) = (false, 0u16);
    loop {
        let now = Instant::now();
        if joined != voice_on {
            voice_on = joined;
            voice::set_on(joined);
        }
        if RECONNECT.swap(false, Ordering::Relaxed) {
            if let Some((at, socket)) = &server {
                let _ = socket.send_to(&Msg::Bye.encode(), *at);
            }
            joined = false;
            put_out = false;
            server = None;
            last_hello = None;
            wait_until = now;
            shared().status = Status::Connecting;
        }
        // The address, looked up again until it's found (a name may not resolve at first).
        if server.is_none() && now >= wait_until {
            // Preserve IPv4 preference for existing hosts and allow IPv6-only endpoints.
            let mut addresses: Vec<_> = cfg.server.to_socket_addrs().into_iter().flatten().collect();
            addresses.sort_by_key(SocketAddr::is_ipv6);
            match addresses.into_iter().find_map(|at| {
                let bind = if at.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
                let socket = UdpSocket::bind(bind).ok()?;
                socket.set_read_timeout(Some(Duration::from_millis(20))).ok()?;
                Some((at, socket))
            }) {
                Some(peer) => server = Some(peer),
                None => {
                    log(&format!("multiplayer: {} not found; trying again in 5 s", cfg.server));
                    shared().status = Status::Refused(format!("{} not found", cfg.server));
                    wait_until = now + Duration::from_secs(5);
                }
            }
        }
        let Some((at, socket)) = &server else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let at = *at;
        if !joined && !put_out && now >= wait_until && last_hello.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1)) {
            last_hello = Some(now);
            let hello = Msg::Hello { name: cfg.name.clone(), game: 0, key: cfg.key, password: cfg.password.clone() };
            let _ = socket.send_to(&hello.encode(), at);
        }
        if joined {
            // 1.1.3B57: 30 a second when moving fast (driving), else 20.
            let fast = shared().local.is_some_and(|st| st.speed > 15.0);
            // 1.1.3B65: 33 a second driving, 25 on foot (B57: 30 and 20): what makes the others' motion look
            // continuous on a link that isn't losing datagrams.
            if now.duration_since(last_send) >= Duration::from_millis(if fast { 30 } else { 40 }) {
                last_send = now;
                let local = shared().local;
                if let Some(mut st) = local {
                    seq = seq.wrapping_add(1).max(1);
                    st.seq = seq;
                    if socket.send_to(&Msg::State(st).encode(), at).is_ok() {
                        let mut s = shared();
                        s.sent = s.sent.wrapping_add(1);
                    }
                }
            }
            // 1.1.3B51: what this player said in the chat, shown to them and sent to the room.
            for line in victory_core::chat::take_outbox() {
                victory_core::chat::push(&cfg.name, &line, true);
                log(&format!("multiplayer chat: {} (you): {line}", cfg.name));
                send_event(What::Chat(line));
            }
            // 1.1.3B61: this player's voice (while N is held).
            for data in voice::take_out() {
                voice_seq = voice_seq.wrapping_add(1);
                let _ = socket.send_to(&Msg::Voice { from: 0, seq: voice_seq, data }.encode(), at);
            }
            // 1.1.3B60: this player's world things.
            for m in std::mem::take(&mut shared().world_out) {
                let _ = socket.send_to(&m.encode(), at);
            }
            // 1.1.3B66: state bags this player's game wants on the server.
            for m in std::mem::take(&mut shared().bags_out) {
                let _ = socket.send_to(&m.encode(), at);
            }
            // 1.1.3B51: room events, each sent three times (at once, then 0.15 s and 0.4 s later).
            let new: Vec<What> = std::mem::take(&mut shared().outbox);
            for what in new {
                event_n = event_n.wrapping_add(1).max(1);
                let msg = Msg::Event(Event { from: 0, n: event_n, what }).encode();
                for after in [0, 150, 400] {
                    resend.push((now + Duration::from_millis(after), msg.clone()));
                }
            }
            resend.retain(|(when, msg)| {
                if now >= *when {
                    let _ = socket.send_to(msg, at);
                    false
                } else {
                    true
                }
            });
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
                        log(&format!("multiplayer: joined as player {id} ({players} of {} playing)", proto::MAX_PLAYERS));
                        if !victory_core::chat::enabled() {
                            victory_core::chat::set_enabled(true);
                            victory_core::chat::push("", "Joined: press T to chat, hold N to talk to those near you", false);
                        }
                    }
                    joined = true;
                    let mut s = shared();
                    s.status = Status::Connected;
                    s.my_id = id;
                }
                Msg::Refused { reason } => {
                    if put_out {
                        continue;
                    }
                    log(&format!("multiplayer: refused: {reason}"));
                    if put_off(&reason) {
                        // 1.1.3B58: an admin kicked or banned this player: out, told why, until they reconnect.
                        put_out = true;
                        joined = false;
                        victory_core::chat::push("Server", &reason, false);
                        let mut s = shared();
                        s.status = Status::Refused(reason);
                        s.remotes.clear();
                    } else if joined {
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
                    let r = s.remotes.entry(state.id).or_insert_with(|| Remote::new(format!("Player {}", state.id)));
                    if r.state.is_none_or(|old| state.seq > old.seq || old.seq - state.seq > 1000) {
                        r.state = Some(state);
                        r.updates = r.updates.wrapping_add(1);
                        let got = Instant::now();
                        // 1.1.3B57: placed by when it was taken (was: when it came).
                        let placed = r.timing.place(state.time_ms, start.elapsed().as_secs_f64() * 1000.0);
                        let when = start + Duration::from_secs_f64(placed.max(0.0) / 1000.0);
                        r.history.push_back((when.min(got), state));
                        while r.history.front().is_some_and(|(t, _)| got.duration_since(*t) > HISTORY) {
                            r.history.pop_front();
                        }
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
                        let r = s.remotes.entry(id).or_insert_with(|| Remote::new(String::new()));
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
                Msg::Relay(e) => take_event(e),
                // 1.1.3B59: everyone's delay (for the scoreboard), and an admin's command for this player.
                Msg::Pings(list) => {
                    let mut s = shared();
                    s.pings = list.into_iter().collect();
                }
                // 1.1.3B60: others' world things.
                Msg::World { from, things } => {
                    if from != 0 {
                        world::receive(from, things);
                    }
                }
                // 1.1.3B61: others' voices, near enough to hear.
                Msg::Voice { from, seq, data } => {
                    if from != 0 && from != shared().my_id {
                        voice::receive(from, seq, &data);
                    }
                }
                Msg::Admin { kind, x, y, z } => {
                    ADMIN_ORDERS.lock().unwrap_or_else(|e| e.into_inner()).push((kind, v3(x, y, z)));
                }
                Msg::SeatTaken { by } => {
                    log(&format!("multiplayer: player {by} was in this seat first; moving"));
                    *SEAT_TAKEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
                }
                // 1.1.3B65: state bags from the others (kept by the server; the trainer's own are sent the
                // same way). Applied by the scripts and the scoreboard, not the world.
                Msg::Data { from, scope, ent, key, value } => {
                    if from != 0 {
                        let mut bags = BAGS.lock().unwrap_or_else(|e| e.into_inner());
                        bags.get_or_insert_with(std::collections::HashMap::new).insert((from, scope, ent, key), value);
                    }
                }
                Msg::Hello { .. }
                | Msg::State(_)
                | Msg::Bye
                | Msg::Event(_)
                | Msg::InfoQuery(_)
                | Msg::Info { .. }
                | Msg::Announce { .. }
                | Msg::ListQuery(_)
                | Msg::List { .. } => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// In the game: this player's character out, the others drawn (1.1.3B47: walking and driving).

/// Another player's person (and their vehicle) in this game.
#[derive(Default)]
struct Avatar {
    person: Thing,
    model: u64,
    /// 1.1.3B63: a different model they've had since when (a change of character once it stays).
    model_since: Option<(u64, Instant)>,
    /// 1.1.3B64: their vehicle's heading last seen (and when), and how fast it turns (radians a second).
    yaw_was: Option<(Instant, f32)>,
    yaw_rate: f32,
    /// The vehicle made for them while they drive one, and its model.
    vehicle: Thing,
    vehicle_model: u64,
    /// When their walk was last pointed on, where to and at what pace, and whether they're walking.
    steered: Option<Instant>,
    aim: V3,
    aim_pace: f32,
    walking: bool,
    /// Whether their legs were last seen moving (walking, running or sprinting), for the log.
    legs: bool,
    /// When their person and vehicle were last made sure to be shown.
    shown: Option<Instant>,
    /// 1.1.3B51: the weapon given to their person (0: none yet), and whether it's being given (a job).
    weapon: u32,
    arming: bool,
    /// 1.1.3B51: their shot count last seen, shots still to fire here, and when the next may go.
    shots_seen: Option<u16>,
    pending_shots: u8,
    next_shot: Option<Instant>,
    /// 1.1.3B51: their person lies dead here.
    dead: bool,
    /// 1.1.3B51: when their vehicle's condition was last matched, and whether its lights were last put on.
    matched: Option<Instant>,
    lights_on: Option<bool>,
    /// 1.1.3B55: their moves last seen, invisible here, the animation last started, their vehicle blown up.
    moves_seen: u16,
    invisible: bool,
    anim_seen: u16,
    exploded: bool,
    /// 1.1.3B55: their bodyguards here, one being made, when they were last pointed on.
    guards: Vec<Thing>,
    making_guard: bool,
    guard_steer: Option<Instant>,
    /// 1.1.3B55: aiming, and where.
    aiming: bool,
    aimed_at: V3,
    /// 1.1.3B55: their vehicle's heading last seen (for its wheels).
    last_yaw: Option<(Instant, f32)>,
    /// 1.1.3B55: the vehicle they got out of, left parked; getting in or out until when.
    parked: Thing,
    entering_until: Option<Instant>,
    leaving_until: Option<Instant>,
    /// 1.1.3B56: their vehicle's doors, tyres and windows as last matched here (on which vehicle), when
    /// they were last read from it; their person hidden while waiting for their vehicle to be here.
    parts: Option<(Thing, u8, u8, u8)>,
    parts_read: Option<Instant>,
    waiting: bool,
    /// 1.1.3B56: their person knocked over here for the fall they're in.
    knocked: bool,
    /// 1.1.3B57: the room their person (and vehicle) was put in, and when.
    room: u32,
    room_set: Option<Instant>,
}

static AVATARS: LazyLock<Mutex<HashMap<u16, Avatar>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Players whose person, or vehicle, is being made (a job).
static MAKING: Mutex<Vec<u16>> = Mutex::new(Vec::new());
static MAKING_VEHICLE: Mutex<Vec<u16>> = Mutex::new(Vec::new());
/// When a player's vehicle may next be tried, after one couldn't be made (so it isn't tried every frame).
static VEHICLE_RETRY: LazyLock<Mutex<HashMap<u16, Instant>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Who is drawn when a player's model isn't a person here (private security, as Kerosene's first guard).
const STAND_IN: &str = "s_m_x_aa_privatesecurityhigh_00";

/// Walk or run straight to a place (1 walk, 2 run, 3 sprint). See [`walk_args`].
const WALK_TO: u64 = 0xB0E1_9074_2894_A84B;

/// 1.1.3B63: the walk's arguments as the game reads them. Its handler copies them as one packed block
/// (read from the game's own code): the place (16 bytes), then the speed (f32) and the time limit (i32)
/// sharing one 8-byte slot, a flag byte and a f32 sharing the next, the final heading, then a person and a
/// place to face (none). B47 to B62 gave the speed and the time limit a slot each, as Kerosene's lab does,
/// so the game read a time limit of 0 and dropped the walk at once: other players never walked, only slid.
pub(crate) fn walk_args(person: Thing, to: V3, pace: f32) -> [u64; 12] {
    let [t0, t1] = cells(to);
    let speed_and_limit = u64::from(pace.to_bits()) | (20_000u64 << 32);
    let flag_and_slide = u64::from(0.5f32.to_bits()) << 32;
    // A final heading of 40000: none (the game's own "no heading").
    let heading = u64::from(40_000f32.to_bits());
    [person[0], person[1], t0, t1, speed_and_limit, flag_and_slide, heading, 0, 0, 0, 0, 0]
}
/// (person, bool): the person ignores the world's events (as Kerosene's bodyguards).
const BLOCK_EVENTS: u64 = 0x9268_240B_6075_56B2;

/// () -> int: the game clock's seconds (hours and minutes are the script features' commands).
const CLOCK_SECONDS: u64 = 0x9D4A_0F7F_49EF_E541;
/// () -> hash: the weather now (the one being changed from, while it changes).
const WEATHER_NOW: u64 = 0x4358_CD16_B414_BD51;

/// (position, &x, &y) -> bool: where a place in the world is on the screen, 0 to 1 across and down (as
/// Kerosene marks the person it inspects); false when it's off the screen.
const ON_SCREEN: u64 = 0x3374_F139_34AF_2850;

/// 1.1.3B51 (each checked against the game's own handler: the cells it reads match these):
/// (person, &hash, 0, bool) -> bool: the weapon in their hands.
const CURRENT_WEAPON: u64 = 0x465F_E2AB_C578_1BB4;
/// (person, hash, equip now, 0, bool, bool, 0): that weapon in their hands.
const HOLD_WEAPON: u64 = 0xAB68_83F3_5209_6D4D;
/// (from, to, damage, bool, weapon, owner, bool, speed, bool): one bullet, as if the owner fired it.
const SHOOT_BULLET: u64 = 0x389F_90D3_7989_AB34;
/// () -> bool: the aiming camera is on.
const AIM_CAM_ACTIVE: u64 = 0x46F6_1F88_9670_BA90;
/// () -> position, (order) -> rotation: the game camera.
const CAM_COORD: u64 = 0xF467_A691_A6AC_DFDF;
const CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
/// (entity, health, killer, bool, bool).
const SET_HEALTH: u64 = 0x7420_54EA_53D8_9812;
/// (vehicle) -> float, (vehicle, float): body and engine condition; (vehicle): all repaired; (vehicle,
/// state): lights (0 as the game likes, 2 on).
const VEHICLE_BODY: u64 = 0x81CC_3E91_BDEE_C47A;
const VEHICLE_ENGINE: u64 = 0xBC4D_DF7E_6F24_0053;
const SET_VEHICLE_BODY: u64 = 0x0D73_985F_AA33_551B;
const SET_VEHICLE_ENGINE: u64 = 0x74B9_AB10_7423_A466;
const VEHICLE_FIXED: u64 = 0x562E_51A9_867E_ED7D;
const VEHICLE_LIGHTS: u64 = 0x6AD3_5182_9D60_F5F1;

/// Every command number here (for the hook's check).
pub(crate) const IDS: [u64; 18] = [
    BLOCK_EVENTS,
    WALK_TO,
    CLOCK_SECONDS,
    WEATHER_NOW,
    ON_SCREEN,
    CURRENT_WEAPON,
    HOLD_WEAPON,
    SHOOT_BULLET,
    AIM_CAM_ACTIVE,
    CAM_COORD,
    CAM_ROT,
    SET_HEALTH,
    VEHICLE_BODY,
    VEHICLE_ENGINE,
    SET_VEHICLE_BODY,
    SET_VEHICLE_ENGINE,
    VEHICLE_FIXED,
    VEHICLE_LIGHTS,
];

/// Whether the radar is shown (the menu's switch; on to start with).
static SHOW_RADAR: AtomicBool = AtomicBool::new(true);

pub(crate) fn show_radar() -> bool {
    SHOW_RADAR.load(Ordering::Relaxed)
}

pub(crate) fn flip_show_radar() -> bool {
    let now = !SHOW_RADAR.fetch_xor(true, Ordering::Relaxed);
    if !now {
        victory_core::menu::set_radar(None);
    }
    now
}

/// Whether the others' shots can hurt this player (the menu's switch; on to start with). Off, their shots
/// are still seen and heard, but go over this player's head.
static HURT: AtomicBool = AtomicBool::new(true);

pub(crate) fn can_be_hurt() -> bool {
    HURT.load(Ordering::Relaxed)
}

pub(crate) fn flip_can_be_hurt() -> bool {
    !HURT.fetch_xor(true, Ordering::Relaxed)
}

/// A heading as radians (the game gives radians; degrees are turned into them, should a build give those).
pub(crate) fn radians(h: f32) -> f32 {
    if h.abs() > std::f32::consts::TAU + 0.5 { h.to_radians() } else { h }
}

/// The way between two angles, `k` of the way from `a` to `b`, the short way round (`turn` a full turn).
fn lerp_angle(a: f32, b: f32, k: f32, turn: f32) -> f32 {
    let mut d = (b - a) % turn;
    if d > turn / 2.0 {
        d -= turn;
    } else if d < -turn / 2.0 {
        d += turn;
    }
    a + d * k
}

/// Another player as they were at `t`: between the two of their states either side of it, or ahead of the
/// last one (by its velocity, at most half a second) when `t` is after it, or the first when before.
pub(crate) fn sample(history: &VecDeque<(Instant, State)>, t: Instant) -> Option<State> {
    let &(last_t, last) = history.back()?;
    if t >= last_t {
        let ahead = t.duration_since(last_t).as_secs_f32().min(0.5);
        let mut s = last;
        s.x += s.vx * ahead;
        s.y += s.vy * ahead;
        s.z += s.vz * ahead;
        // 1.1.3B65: and round, at the turning speed they sent, so a car whose next state is late turns on
        // rather than sliding straight until it comes.
        if s.ang_vz.is_finite() && s.ang_vz.abs() > 0.02 && ahead > 0.0 {
            let turn = rotation_turn();
            let wrapped = |a: f32, turn: f32| {
                let mut v = a % turn;
                if v > turn / 2.0 {
                    v -= turn;
                } else if v < -turn / 2.0 {
                    v += turn;
                }
                v
            };
            let by = s.ang_vz * ahead;
            s.heading = wrapped(s.heading + by, std::f32::consts::TAU);
            s.yaw = wrapped(s.yaw + by * turn / std::f32::consts::TAU, turn);
        }
        return Some(s);
    }
    let after = history.iter().position(|(when, _)| *when > t)?;
    if after == 0 {
        return Some(history[0].1);
    }
    let (ta, a) = history[after - 1];
    let (tb, b) = history[after];
    let span = tb.duration_since(ta).as_secs_f32();
    let k = if span > 0.0 { (t.duration_since(ta).as_secs_f32() / span).clamp(0.0, 1.0) } else { 1.0 };
    // A jump (a teleport) isn't slid across.
    let jump = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt() > 30.0;
    if jump || a.vehicle != b.vehicle {
        return Some(if k < 0.5 { a } else { b });
    }
    let mix = |p: f32, q: f32| p + (q - p) * k;
    let mut s = b;
    s.x = mix(a.x, b.x);
    s.y = mix(a.y, b.y);
    s.z = mix(a.z, b.z);
    s.vx = mix(a.vx, b.vx);
    s.vy = mix(a.vy, b.vy);
    s.vz = mix(a.vz, b.vz);
    s.speed = mix(a.speed, b.speed);
    s.heading = lerp_angle(a.heading, b.heading, k, std::f32::consts::TAU);
    s.pitch = mix(a.pitch, b.pitch);
    s.roll = mix(a.roll, b.roll);
    s.yaw = lerp_angle(a.yaw, b.yaw, k, if a.yaw.abs() > 7.0 || b.yaw.abs() > 7.0 { 360.0 } else { std::f32::consts::TAU });
    Some(s)
}

/// The weapon in a person's hands (its hash), 0 for none or not known.
fn current_weapon(p: Thing) -> u32 {
    #[repr(C, align(16))]
    struct Out([u64; 2]);
    let mut out = Out([0; 2]);
    let r = call(CURRENT_WEAPON, &with(p, &[out.0.as_mut_ptr() as u64, 0, b(true)]));
    if yes(r) { out.0[0] as u32 } else { 0 }
}

/// Whether the camera's rotations are in degrees (as Kerosene learns it: the camera looks at the player when
/// not aiming, so the reading that points at them is the right one). Not known yet: degrees.
static CAM_VOTES: Mutex<(u32, u32, Option<bool>)> = Mutex::new((0, 0, None));

fn camera_degrees() -> bool {
    CAM_VOTES.lock().unwrap_or_else(|e| e.into_inner()).2.unwrap_or(true)
}

/// Which way a camera rotation (pitch, roll, yaw) points.
pub(crate) fn camera_way(rot: V3, degrees: bool) -> V3 {
    let k = if degrees { std::f32::consts::PI / 180.0 } else { 1.0 };
    let (yaw, pitch) = (rot.z * k, rot.x * k);
    v3(-yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos(), pitch.sin())
}

fn dot(a: V3, b: V3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn unit(v: V3) -> V3 {
    let l = length(v);
    if l > 1e-5 { v3(v.x / l, v.y / l, v.z / l) } else { v3(0.0, 1.0, 0.0) }
}

fn learn_camera_units(me: Thing, driving: bool, aiming: bool) {
    let mut votes = CAM_VOTES.lock().unwrap_or_else(|e| e.into_inner());
    if votes.2.is_some() || driving || aiming {
        return;
    }
    let cam = super::super::from_cells(&call(CAM_COORD, &[]));
    let rot = super::super::from_cells(&call(CAM_ROT, &[i(2)]));
    let p = position(me);
    let to_me = unit(v3(p.x - cam.x, p.y - cam.y, p.z + 0.4 - cam.z));
    let (dd, dr) = (dot(camera_way(rot, true), to_me), dot(camera_way(rot, false), to_me));
    if !dd.is_finite() || !dr.is_finite() || (dd - dr).abs() < 0.4 {
        return;
    }
    if dd > 0.8 && dd > dr {
        votes.0 += 1;
    }
    if dr > 0.8 && dr > dd {
        votes.1 += 1;
    }
    if votes.0 >= 12 && votes.0 > votes.1 * 4 {
        votes.2 = Some(true);
        log("multiplayer: camera rotations are degrees");
    } else if votes.1 >= 12 && votes.1 > votes.0 * 4 {
        votes.2 = Some(false);
        log("multiplayer: camera rotations are radians");
    }
}

/// Where this player aims: another player's person the camera points at (within 300 m, near the line), or
/// a spot 120 m along it.
fn aim_point() -> V3 {
    let cam = super::super::from_cells(&call(CAM_COORD, &[]));
    let way = camera_way(super::super::from_cells(&call(CAM_ROT, &[i(2)])), camera_degrees());
    let mut best: Option<(f32, V3)> = None;
    for a in AVATARS.lock().unwrap_or_else(|e| e.into_inner()).values() {
        if !exists(a.person) {
            continue;
        }
        let p = position(a.person);
        let chest = v3(p.x, p.y, p.z + 0.3);
        let v = minus(chest, cam);
        let along = dot(v, way);
        if !(0.5..300.0).contains(&along) {
            continue;
        }
        let off = length(minus(v, v3(way.x * along, way.y * along, way.z * along)));
        if off < (along * 0.03).max(1.5) && best.is_none_or(|b| along < b.0) {
            best = Some((along, chest));
        }
    }
    best.map_or_else(|| plus(cam, way, 120.0), |b| b.1)
}

/// Where this player points, for a ping: what they're aiming at, else a spot on the ground-ish 40 m along the
/// camera (aim_point's other player or 120 m spot while aiming).
fn point_at(me: Thing) -> V3 {
    let player = super::super::int(call(super::super::id::PLAYER_NUMBER, &[]));
    let mut target: Thing = [0, 0];
    if yes(call(super::super::id::AIMED_AT, &[i(player), target.as_mut_ptr() as u64])) && is(target) {
        return position(target);
    }
    if yes(call(AIM_CAM_ACTIVE, &[])) {
        return aim_point();
    }
    let cam = super::super::from_cells(&call(CAM_COORD, &[]));
    let way = camera_way(super::super::from_cells(&call(CAM_ROT, &[i(2)])), camera_degrees());
    let here = position(me);
    let mut at = plus(cam, way, 40.0);
    // Never far under or over where the player stands.
    at.z = at.z.clamp(here.z - 5.0, here.z + 30.0);
    at
}

/// When this player last fired (for telling a bullet from a punch).
fn shot_lately(now: Instant) -> bool {
    SHOTS.lock().unwrap_or_else(|e| e.into_inner()).1.is_some_and(|t| now.duration_since(t) < Duration::from_millis(600))
}

/// This player's shots so far: one more for each shot seen (at most one each 80 ms).
static SHOTS: Mutex<(u16, Option<Instant>)> = Mutex::new((0, None));

fn count_shots(shooting: bool, now: Instant) -> u16 {
    let mut s = SHOTS.lock().unwrap_or_else(|e| e.into_inner());
    if shooting && s.1.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(80)) {
        s.0 = s.0.wrapping_add(1);
        s.1 = Some(now);
    }
    s.0
}

/// Shots another player fired since last seen (none the first time, nor after a jump in the count).
pub(crate) fn new_shots(seen: Option<u16>, now: u16) -> u8 {
    match seen {
        Some(before) => {
            let n = now.wrapping_sub(before);
            if n < 60 { n.min(6) as u8 } else { 0 }
        }
        None => 0,
    }
}

/// Another player's weapon given to their person here (a job) when it changes.
fn arm(a: &mut Avatar, player: u16, st: &State) {
    if st.weapon == 0 || st.weapon == a.weapon || a.arming || !super::weapons::WEAPONS.iter().any(|w| w.0 == st.weapon) {
        return;
    }
    a.arming = true;
    JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::AvatarWeapon(player));
}

/// The job that puts another player's weapon in their person's hands.
pub(crate) fn arm_avatar(player: u16) -> String {
    let Some(weapon) = shared().remotes.get(&player).and_then(|r| r.state).map(|st| st.weapon) else { return String::new() };
    let Some(person) = AVATARS.lock().unwrap_or_else(|e| e.into_inner()).get(&player).map(|a| a.person) else { return String::new() };
    let given = super::give_item(person, weapon, 9999);
    if let Err(why) = &given {
        log(&format!("multiplayer: player {player}'s weapon {weapon:08X} couldn't be given: {why}"));
    }
    call(HOLD_WEAPON, &with(person, &[u64::from(weapon), b(true), 0, b(false), b(false), 0]));
    if let Some(a) = AVATARS.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&player) {
        a.arming = false;
        // Not tried again for this weapon even if the give failed (the shots still show).
        a.weapon = weapon;
    }
    String::new()
}

/// Another player's shots, fired here from their person's gun to where they aimed. A shot aimed at (near)
/// this player hits this player where they are now, when they can be hurt; when they can't, it goes over.
fn shoot(a: &mut Avatar, st: &State, me: Thing, now: Instant) {
    let fresh = new_shots(a.shots_seen, st.shots);
    a.shots_seen = Some(st.shots);
    // 1.1.3B61: a weapon that throws or fires something that flies is sent as the thing itself (Throw).
    if st.weapon == 0 || sync::flies(st.weapon) {
        a.pending_shots = 0;
        return;
    }
    a.pending_shots = a.pending_shots.saturating_add(fresh).min(6);
    if a.pending_shots == 0 || a.next_shot.is_some_and(|t| now < t) {
        return;
    }
    a.pending_shots -= 1;
    a.next_shot = Some(now + Duration::from_millis(90));
    let p = position(a.person);
    let aim = v3(st.aim_x, st.aim_y, st.aim_z);
    let way = unit(v3(aim.x - p.x, aim.y - p.y, 0.0));
    // 1.1.3B57: from a vehicle (its guns, or out of the window), from just outside it, not inside it.
    let car = if exists(a.vehicle) { a.vehicle } else { vehicle_of(a.person) };
    let from = if is(car) {
        let c = position(car);
        v3(c.x + way.x * 3.0, c.y + way.y * 3.0, c.z + 1.0)
    } else {
        v3(p.x + way.x * 0.5, p.y + way.y * 0.5, p.z + 0.5)
    };
    let mine = position(me);
    let chest = v3(mine.x, mine.y, mine.z + 0.3);
    let at_me = length(minus(aim, chest)) < 2.5;
    let to = match (at_me, can_be_hurt()) {
        (true, true) => chest,
        (true, false) => v3(chest.x, chest.y, chest.z + 4.0),
        _ => aim,
    };
    // A little past the spot, so the bullet reaches it.
    let to = plus(from, minus(to, from), 1.15);
    let damage = if at_me && !can_be_hurt() { 0 } else { 25 };
    let [f0, f1] = cells(from);
    let [t0, t1] = cells(to);
    call(SHOOT_BULLET, &[f0, f1, t0, t1, i(damage), b(true), u64::from(st.weapon), a.person[0], a.person[1], b(true), f(-1.0), b(false)]);
    // 1.1.3B55: their explosive bullets explode here too, where they aimed (at this player when it was).
    if length(minus(aim, from)) < 150.0 {
        sync::explosive_shot(st, if at_me && can_be_hurt() { chest } else { aim }, at_me);
    }
    // On foot, they face where they shoot.
    if st.vehicle == 0 {
        call(id::SET_HEADING, &with(a.person, &[f((-way.x).atan2(way.y))]));
    }
}

/// Their vehicle's condition matched here once a second (repaired when theirs was), and its lights on at
/// night.
fn vehicle_details(a: &mut Avatar, st: &State, now: Instant) {
    let v = a.vehicle;
    if !exists(v) || a.matched.is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
        return;
    }
    a.matched = Some(now);
    if st.body > 0.0 || st.engine > 0.0 {
        let body = super::super::float(call(VEHICLE_BODY, &with(v, &[])));
        let engine = super::super::float(call(VEHICLE_ENGINE, &with(v, &[])));
        if body.is_finite() && engine.is_finite() {
            if st.body > body + 150.0 || st.engine > engine + 150.0 {
                call(VEHICLE_FIXED, &with(v, &[]));
                // 1.1.3B56: its windows and tyres come back with it; read again and matched to theirs.
                a.parts_read = None;
            }
            if (st.body - body).abs() > 40.0 {
                call(SET_VEHICLE_BODY, &with(v, &[f(st.body)]));
            }
            if (st.engine - engine).abs() > 40.0 {
                call(SET_VEHICLE_ENGINE, &with(v, &[f(st.engine)]));
            }
        }
    }
    if st.clock != proto::NO_CLOCK {
        let hour = st.clock / 3600;
        let night = !(6..20).contains(&hour);
        if a.lights_on != Some(night) {
            a.lights_on = Some(night);
            call(VEHICLE_LIGHTS, &with(v, &[i(if night { 2 } else { 0 })]));
        }
    }
}

/// Things other players spawned, made here (1.1.3B51), with who spawned each.
static REMOTE_MADE: Mutex<Vec<(u16, Thing)>> = Mutex::new(Vec::new());
/// Others' spawns waiting for a job to make them.
static TO_MAKE: Mutex<VecDeque<Spawned>> = Mutex::new(VecDeque::new());
/// The most of one player's spawns kept here (the oldest goes).
const SPAWNS_KEPT: usize = 20;

/// Each frame: this player's new vehicle found and told; the others' spawns queued to be made; their
/// clears, and gone players' things, removed.
fn spawns_frame(me: Thing, remotes: &[(u16, State, State)]) {
    let pending = *SPAWNED_VEHICLE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((model, left)) = pending {
        let [p0, p1] = cells(position(me));
        let v: Thing = super::super::thing(call(super::super::id::CLOSEST_VEHICLE, &[p0, p1, f(25.0), 0, i(70)]));
        let found = is(v) && call(super::super::id::MODEL, &with(v, &[]))[0] == model;
        if found {
            tell_spawn(proto::SPAWN_VEHICLE, model, position(v), heading(v));
        }
        *SPAWNED_VEHICLE.lock().unwrap_or_else(|e| e.into_inner()) = if found || left <= 1 { None } else { Some((model, left - 1)) };
    }
    let (spawns, unspawns): (Vec<Spawned>, Vec<u16>) = {
        let mut s = shared();
        (s.spawns.drain(..).collect(), std::mem::take(&mut s.unspawns))
    };
    for sp in spawns {
        TO_MAKE.lock().unwrap_or_else(|e| e.into_inner()).push_back(sp);
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::RemoteSpawn);
    }
    let mut made = REMOTE_MADE.lock().unwrap_or_else(|e| e.into_inner());
    if made.is_empty() {
        return;
    }
    let my_id = shared().my_id;
    made.retain(|(player, t)| {
        let cleared = unspawns.contains(player);
        let here = *player == my_id || remotes.iter().any(|r| r.0 == *player);
        if cleared {
            super::delete(*t);
        } else if !here {
            // 1.1.3B57: they left: what they spawned stays, left to the game (was: deleted).
            hand_over(*t);
        }
        !cleared && here
    });
}

/// The job that makes one thing another player spawned, where they spawned it.
pub(crate) fn make_remote_spawn() -> String {
    let Some(sp) = TO_MAKE.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { return String::new() };
    let who = shared().remotes.get(&sp.player).map(|r| r.name.clone()).unwrap_or_default();
    load_model(sp.model, 6000);
    let made = if sp.kind == proto::SPAWN_PERSON {
        if !yes(call(id::IS_PERSON_MODEL, &[sp.model])) {
            model_done(sp.model);
            return String::new();
        }
        make_person(sp.model, sp.at, sp.heading)
    } else {
        super::make_vehicle(sp.model, sp.at, sp.heading)
    };
    model_done(sp.model);
    match made {
        Ok(t) if exists(t) => {
            call(id::KEEP, &with(t, &[b(true), b(true)]));
            let mut all = REMOTE_MADE.lock().unwrap_or_else(|e| e.into_inner());
            all.push((sp.player, t));
            let theirs = all.iter().filter(|m| m.0 == sp.player).count();
            if theirs > SPAWNS_KEPT
                && let Some(oldest) = all.iter().position(|m| m.0 == sp.player)
            {
                let (_, old) = all.remove(oldest);
                super::delete(old);
            }
            log(&format!("multiplayer: made {who}'s spawned {}", if sp.kind == proto::SPAWN_PERSON { "person" } else { "vehicle" }));
        }
        Ok(_) => {}
        Err(why) => log(&format!("multiplayer: {who}'s spawned {:#018x} couldn't be made: {why}", sp.model)),
    }
    String::new()
}

/// Whether names are shown over the other players (the menu's switch; on to start with).
static SHOW_NAMES: AtomicBool = AtomicBool::new(true);

pub(crate) fn show_names() -> bool {
    SHOW_NAMES.load(Ordering::Relaxed)
}

/// Turns names over players on or off; whether they're on now.
pub(crate) fn flip_show_names() -> bool {
    let now = !SHOW_NAMES.fetch_xor(true, Ordering::Relaxed);
    if !now {
        victory_core::menu::set_tags(Vec::new());
    }
    now
}

/// Names further away than this aren't shown.
const NAMES_WITHIN: f32 = 400.0;

/// Horizontal bearing relative to the camera. Keep labels inset so their text fits the overlay.
fn compass_edge(dx: f32, dy: f32, forward: V3) -> Option<(f32, f32)> {
    let right = dx * forward.y - dy * forward.x;
    let ahead = dx * forward.x + dy * forward.y;
    let scale = right.abs().max(ahead.abs());
    if !scale.is_finite() || scale < 0.001 { return None; }
    Some((0.5 + 0.35 * right / scale, 0.5 - 0.38 * ahead / scale))
}

/// Where a place in the world is on the screen (0 to 1 across and down), if it's on it.
fn on_screen(at: V3) -> Option<(f32, f32)> {
    #[repr(C, align(16))]
    struct Out([f32; 4]);
    let (mut x, mut y) = (Out([0.0; 4]), Out([0.0; 4]));
    let [p0, p1] = cells(at);
    let r = call(ON_SCREEN, &[p0, p1, x.0.as_mut_ptr() as u64, y.0.as_mut_ptr() as u64]);
    let (sx, sy) = (x.0[0], y.0[0]);
    (yes(r) && (0.0..=1.0).contains(&sx) && (0.0..=1.0).contains(&sy)).then_some((sx, sy))
}

/// The text over a player: their name, and how far they are once they're more than 50 m away.
pub(crate) fn tag_text(name: &str, metres: f32, health: u8, wanted: u8) -> String {
    let name = if name.trim().is_empty() { "Player" } else { name.trim() };
    let mut text = name.to_string();
    // 1.1.3B55: their health when hurt, and their wanted stars.
    if health < 100 {
        text += &format!("  {health}%");
    }
    if wanted > 0 {
        text += "  ";
        text += &"★".repeat(usize::from(wanted.min(5)));
    }
    if metres > 50.0 {
        text += &format!("  {metres:.0} m");
    }
    text
}

/// A player's person and all theirs here removed (they left, or their person is made again).
/// 1.1.3B57: their vehicle this player is in is left to the game (to drive on), not deleted under them.
fn remove_avatar(a: Avatar, me: Thing) {
    let mine = vehicle_of(me);
    super::delete(a.person);
    for v in [a.vehicle, a.parked] {
        if is(v) && v == mine {
            hand_over(v);
            log("multiplayer: the vehicle you're in was theirs; it's left to you");
        } else {
            super::delete(v);
        }
    }
    for g in a.guards {
        super::delete(g);
    }
}

/// The difference between two clock times, either way round midnight, in seconds.
pub(crate) fn clock_gap(a: u32, b: u32) -> u32 {
    let d = a.abs_diff(b) % 86_400;
    d.min(86_400 - d)
}

/// The room's shared clock and weather (1.1.3B49): everyone but the host follows the host's clock when
/// it's more than a minute off, and the host's weather each time it changes.
struct WorldSync {
    next: Option<Instant>,
    weather_applied: u32,
}

static WORLD: Mutex<WorldSync> = Mutex::new(WorldSync { next: None, weather_applied: 0 });

fn follow_world(host: &State, mine: &State) {
    let mut w = WORLD.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if w.next.is_some_and(|t| now < t) {
        return;
    }
    w.next = Some(now + Duration::from_secs(1));
    if host.clock != proto::NO_CLOCK && mine.clock != proto::NO_CLOCK && clock_gap(host.clock, mine.clock) > 60 {
        let (h, m, sec) = (host.clock / 3600, host.clock / 60 % 60, host.clock % 60);
        call(super::super::id::CLOCK_TIME, &[i(h as i32), i(m as i32), i(sec as i32), b(false)]);
        log(&format!("multiplayer: clock set to the host's, {h:02}:{m:02}"));
    }
    if host.weather != 0 && host.weather != w.weather_applied {
        w.weather_applied = host.weather;
        if host.weather != mine.weather {
            call(super::super::id::WEATHER, &[u64::from(host.weather), b(true), b(false), b(true), f(0.0), b(false), b(false)]);
            log(&format!("multiplayer: weather set to the host's ({:08X})", host.weather));
        }
    }
}

/// Every ten seconds, how multiplayer is going, in the log: what's sent and received, and how far each other
/// player's person is drawn from where they are.
static DIAGNOSE: Mutex<Option<(Instant, u32, Vec<(u16, u32)>)>> = Mutex::new(None);
/// The last ten seconds' rates, for the menu: sent a second, and each other player's updates a second.
static RATES: Mutex<Option<(f32, Vec<(u16, f32)>)>> = Mutex::new(None);

/// Sent a second and each other player's updates a second, over the last ten seconds (None at first).
pub(crate) fn rates() -> Option<(f32, Vec<(u16, f32)>)> {
    RATES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn diagnose(lines: &[(u16, f32, bool, &'static str)]) {
    let mut d = DIAGNOSE.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let (sent, got) = counts();
    match d.as_ref() {
        Some((then, _, _)) if now.duration_since(*then) < Duration::from_secs(10) => return,
        Some((then, sent_then, got_then)) => {
            let secs = now.duration_since(*then).as_secs_f32().max(0.1);
            let sending = sent.wrapping_sub(*sent_then) as f32 / secs;
            let mut text = format!("multiplayer: sending {sending:.0}/s");
            let mut each = Vec::new();
            for (id, n) in &got {
                let before = got_then.iter().find(|g| g.0 == *id).map_or(0, |g| g.1);
                let drawn = lines.iter().find(|l| l.0 == *id);
                let rate = n.wrapping_sub(before) as f32 / secs;
                each.push((*id, rate));
                text += &format!(
                    "; player {id}: {rate:.0} updates/s, {}",
                    match drawn {
                        Some((_, off, driving, how)) => {
                            format!("drawn {off:.1} m from where they are{}, {how}", if *driving { " (driving)" } else { "" })
                        }
                        None => "not drawn yet".to_string(),
                    }
                );
                // 1.1.3B62: how their walk went while they moved on foot.
                if let Some((frames, legs, ratio)) = WALK_STATS.lock().unwrap_or_else(|e| e.into_inner()).remove(id)
                    && frames > 0
                {
                    text += &format!(" (moving on foot: legs moving in {}% of frames, move ratio {:.1})", legs * 100 / frames, ratio / frames as f32);
                }
            }
            log(&text);
            *RATES.lock().unwrap_or_else(|e| e.into_inner()) = Some((sending, each));
        }
        None => {}
    }
    *d = Some((now, sent, got));
}

/// This player's last position and velocity (worked out from how far they went: the game has no command
/// for it in the community's lists).
static MOTION: Mutex<Option<(Instant, V3, V3)>> = Mutex::new(None);
/// 1.1.3B65: this vehicle's rotation last frame and when, so the state can carry how fast it turns
/// (radians a second) rather than the others guessing it from the heading, a state behind.
static ROT_WAS: Mutex<Option<(Instant, V3)>> = Mutex::new(None);

/// The rotation's change between the last two frames, in radians a second (0 when it can't be known).
fn angular_velocity(now_rot: V3, now: Instant) -> V3 {
    let mut was = ROT_WAS.lock().unwrap_or_else(|e| e.into_inner());
    let v = match *was {
        Some((t, last)) => {
            let dt = now.duration_since(t).as_secs_f32();
            if dt >= 0.005 && dt < 0.5 {
                let turn = rotation_turn();
                let d = |a: f32, b: f32| {
                    let mut off = (b - a) % turn;
                    if off > turn / 2.0 {
                        off -= turn;
                    } else if off < -turn / 2.0 {
                        off += turn;
                    }
                    (off / dt).clamp(-6.0, 6.0)
                };
                v3(d(last.x, now_rot.x), d(last.y, now_rot.y), d(last.z, now_rot.z))
            } else {
                v3(0.0, 0.0, 0.0)
            }
        }
        None => v3(0.0, 0.0, 0.0),
    };
    if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
        *was = Some((now, now_rot));
    }
    v
}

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
/// 1.1.3B62: a walking person is only moved by hand when this far off (B61 and before: 0.75 m, which was
/// nearly every frame, and setting a person's position every frame stops their walk being drawn: they slid
/// along standing, "legs not moving" in every log). Closer, the walk itself is left to catch up.
const NUDGE_ON_FOOT: f32 = 4.0;
/// Further behind than this, the walk is sped up a pace (walk to run, run to sprint) to catch up.
const CATCH_UP_ON_FOOT: f32 = 1.0;
/// (person) -> float: how fast the person is trying to move (0 still, 1 walk, 2 run, 3 sprint).
const MOVE_RATIO: u64 = 0x357A_EC12_7AE8_2B59;

/// 1.1.3B62: for the log, each player's last 10 s on foot while moving: frames, frames with their legs
/// moving, and the sum of the move ratio their person had.
static WALK_STATS: LazyLock<Mutex<HashMap<u16, (u32, u32, f32)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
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

/// Moves a person or vehicle a little without stopping what it's doing (its walk or run goes on), as
/// Kerosene's lab nudges a running person.
fn nudge(t: Thing, at: V3) {
    let [p0, p1] = cells(at);
    call(id::SET_POSITION_EXACT, &with(t, &[p0, p1, b(true), b(true), b(false), f(-1.0)]));
}

/// Where a walking person is sent: well ahead of where the player is, the way they're going, so the walk
/// never arrives and stops between updates.
pub(crate) fn walk_aim(should: V3, vel: V3) -> V3 {
    let flat = (vel.x * vel.x + vel.y * vel.y).sqrt();
    if flat < 0.3 {
        return should;
    }
    let ahead = 1.5 + 6.0 / flat;
    v3(should.x + vel.x * ahead, should.y + vel.y * ahead, should.z)
}

fn set_velocity(t: Thing, v: V3) {
    let [p0, p1] = cells(v);
    call(super::super::id::SET_VELOCITY, &with(t, &[p0, p1]));
}

/// Further off than this, a vehicle is also moved a little each frame (closer, the velocity it's given
/// closes the gap, leaving it free to bump and be bumped). 1.1.3B56: 3 m (was 1.5 m).
const NUDGE_DRIVING: f32 = 3.0;

/// 1.1.3B56: whether vehicle rotations are in degrees (learned from this player's own vehicle: its heading
/// is in radians, its yaw the same turn in the rotation's units). Not known yet: degrees.
static ROTATION_RADIANS: AtomicBool = AtomicBool::new(false);

/// How close two angles are, the short way round (`turn` a full turn).
fn angle_apart(a: f32, b: f32, turn: f32) -> f32 {
    let d = (a - b).rem_euclid(turn);
    d.min(turn - d)
}

/// Which units a yaw is in, from the same heading in radians: Some(true) for degrees, Some(false) for
/// radians, None when it can't be told (near no turn at all, or neither fits).
pub(crate) fn rotation_units(yaw: f32, heading: f32) -> Option<bool> {
    if !yaw.is_finite() || !heading.is_finite() || angle_apart(heading, 0.0, std::f32::consts::TAU) < 0.2 {
        return None;
    }
    let as_degrees = angle_apart(yaw, heading.to_degrees(), 360.0) < 3.0;
    let as_radians = angle_apart(yaw, heading, std::f32::consts::TAU) < 0.05;
    match (as_degrees, as_radians) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

fn learn_rotation_units(yaw: f32, heading: f32) {
    if let Some(degrees) = rotation_units(yaw, heading) {
        ROTATION_RADIANS.store(!degrees, Ordering::Relaxed);
    }
}

/// 1.1.3B63: (entity, world vector in radians a second): its turning speed.
const ANGULAR_VELOCITY: u64 = 0x6C02_4422_F1CA_C1EA;
/// 1.1.3B64: (entity) -> bool: off the ground.
const IN_AIR: u64 = 0xB68D_FF49_7791_C813;
/// (entity, relative) -> vector: its velocity.
const SPEED_VECTOR: u64 = 0x95BE_623A_0D24_F67E;
/// (vehicle, metres a second, bool): its speed along where it faces, wheels and all.
const FORWARD_SPEED: u64 = 0x60ED_0918_0606_D50B;
/// (vehicle, bool): its handbrake.
const HANDBRAKE: u64 = 0x3B16_68EF_6E41_AE51;

/// The way from `from` to `to` round the short side, signed (`turn` a full turn).
pub(crate) fn signed_turn(from: f32, to: f32, turn: f32) -> f32 {
    let d = (to - from).rem_euclid(turn);
    if d > turn / 2.0 { d - turn } else { d }
}

/// The turning speed (radians a second, left positive) that closes a heading gap in about a fifth of a
/// second, at most 4 radians a second.
pub(crate) fn yaw_rate(off: f32, turn: f32) -> f32 {
    (off * std::f32::consts::TAU / turn * 5.0).clamp(-4.0, 4.0)
}

/// A full turn in the rotation's units.
fn rotation_turn() -> f32 {
    if ROTATION_RADIANS.load(Ordering::Relaxed) { std::f32::consts::TAU } else { 360.0 }
}

/// How much of the way to their tilt and heading a vehicle is turned this frame: most of it (a knock shows
/// for a moment before it's pulled straight), all of it when more than a twelfth of a turn off.
pub(crate) fn turn_share(off: f32, turn: f32, dt: f32) -> f32 {
    if off > turn / 12.0 { 1.0 } else { (dt * 15.0).clamp(0.25, 0.7) }
}

/// 1.1.3B56: their vehicle turned towards their tilt and heading, rather than set to it each frame (which
/// left no room for a crash or a bump to show).
fn blend_rotation(v: Thing, st: &State, at_once: bool, dt: f32) {
    let turn = rotation_turn();
    let cur = super::super::from_cells(&call(super::super::id::ROTATION, &with(v, &[i(2)])));
    let want = v3(st.pitch, st.roll, st.yaw);
    let off = angle_apart(cur.x, want.x, turn).max(angle_apart(cur.y, want.y, turn)).max(angle_apart(cur.z, want.z, turn));
    let k = if at_once || !off.is_finite() { 1.0 } else { turn_share(off, turn, dt) };
    let to = if k >= 1.0 { want } else { v3(lerp_angle(cur.x, want.x, k, turn), lerp_angle(cur.y, want.y, k, turn), lerp_angle(cur.z, want.z, k, turn)) };
    let [p0, p1] = cells(to);
    call(super::super::id::SET_ROTATION, &with(v, &[p0, p1, i(2), b(true)]));
}

/// 1.1.3B56: their person hidden while it waits for the vehicle they're in to be here (so nobody is seen
/// sitting in the air), and shown again once it's in one or they're on foot (unless they're invisible).
fn waiting(a: &mut Avatar, on: bool) {
    if a.waiting != on {
        a.waiting = on;
        super::super::set(super::super::id::VISIBLE, a.person, !on && !a.invisible);
    }
}

/// 1.1.3B57: a made thing left to the game, like any of its own (no longer kept, can be hurt), rather than
/// deleted: their vehicle this player is in, or what a player who left had spawned.
fn hand_over(t: Thing) {
    if !exists(t) {
        return;
    }
    super::super::set(super::super::id::INVINCIBLE, t, false);
    super::super::set(super::super::id::CAN_BE_HURT, t, true);
    #[repr(C, align(16))]
    struct Handle([u64; 2]);
    let mut h = Handle(t);
    call(sync::cmd::NO_LONGER_NEEDED, &[h.0.as_mut_ptr() as u64]);
}

/// The unarmed "weapon" (as the game names it when nothing is in hand).
const UNARMED: u32 = 0xA271_9263;

/// 1.1.3B57: the server's word that this player's seat was another's first (when it came).
static SEAT_TAKEN: Mutex<Option<Instant>> = Mutex::new(None);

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
    // 1.1.3B65: how fast this vehicle turns (0 on foot), for the others to turn it by.
    let w = if driving { angular_velocity(rot, now) } else { v3(0.0, 0.0, 0.0) };
    let mut flags = 0;
    if yes(call(id::IS_DEAD, &with(me, &[]))) {
        flags |= proto::FLAG_DEAD;
    }
    let shooting = yes(call(super::super::id::IS_SHOOTING, &with(me, &[])));
    if shooting {
        flags |= proto::FLAG_SHOOTING;
    }
    // 1.1.3B51: the weapon in hand, where it's aimed, and shots fired. 1.1.3B57: in a vehicle with guns of its
    // own and none in hand, the vehicle's.
    let weapon = current_weapon(me);
    let weapon = if driving && (weapon == 0 || weapon == UNARMED) { sync::vehicle_weapon(me) } else { weapon };
    // 1.1.3B61: this player's grenade, molotov or rocket, sent as it leaves them.
    sync::send_throws(me, weapon, Instant::now());
    // 1.1.3B59: an admin's commands (OdzAdmin): moved somewhere, frozen or let go, healed.
    let orders: Vec<(u8, V3)> = std::mem::take(&mut *ADMIN_ORDERS.lock().unwrap_or_else(|e| e.into_inner()));
    for (kind, to) in orders {
        let line = match kind {
            proto::ADMIN_TELEPORT if to.x.is_finite() && to.y.is_finite() && to.z.is_finite() => {
                put_exact(body, to);
                "An admin moved you"
            }
            proto::ADMIN_FREEZE => {
                for t in [me, my_vehicle] {
                    if is(t) {
                        call(super::super::id::FREEZE, &with(t, &[b(true)]));
                    }
                }
                "An admin froze you"
            }
            proto::ADMIN_UNFREEZE => {
                for t in [me, my_vehicle] {
                    if is(t) {
                        call(super::super::id::FREEZE, &with(t, &[b(false)]));
                    }
                }
                "An admin let you move again"
            }
            proto::ADMIN_HEAL => {
                let max = super::super::int(call(id::MAX_HEALTH, &with(me, &[b(false)])));
                if max > 0 {
                    call(super::super::id::SET_HEALTH, &with(me, &[i(max), 0, 0, b(false), b(false)]));
                }
                "An admin healed you"
            }
            _ => continue,
        };
        log(&format!("multiplayer: {line}"));
        victory_core::chat::push("Server", line, false);
    }
    // 1.1.3B59: the scoreboard (PageUp in the game), while on a server.
    let rows = scoreboard();
    victory_core::menu::set_board((!rows.is_empty()).then(|| {
        let title = shared().config.as_ref().map(|c| c.server.clone()).unwrap_or_default();
        (title, rows.into_iter().map(|(id, name, ping, me)| victory_core::menu::BoardRow { id, name, ping, me }).collect())
    }));
    // 1.1.3B57: moved out of a seat another player was in first (the server says).
    let taken = SEAT_TAKEN.lock().unwrap_or_else(|e| e.into_inner()).take();
    if taken.is_some_and(|t| now.duration_since(t) < Duration::from_secs(2)) && driving {
        let line = sync::move_seat(me, my_vehicle);
        victory_core::chat::push("", &line, false);
    }
    let aiming = weapon != 0 && yes(call(AIM_CAM_ACTIVE, &[]));
    if aiming {
        flags |= proto::FLAG_AIMING;
    }
    learn_camera_units(me, driving, aiming);
    let aim = if weapon != 0 && (aiming || shooting) { aim_point() } else { at };
    let shots = count_shots(shooting, now);
    // 1.1.3B55: health, wanted level, moves, animation, bodyguards.
    let (health, wanted, moves, anim, guards, guard_model) = sync::local(me, if driving { my_vehicle } else { [0, 0] }, length(vel) > 0.6);
    let (doors, tyres, windows) = if driving { sync::parts(my_vehicle, now) } else { (0, 0, 0) };
    if driving {
        learn_rotation_units(rot.z, radians(heading(my_vehicle)));
    }
    let (body_health, engine_health) = if driving {
        (super::super::float(call(VEHICLE_BODY, &with(my_vehicle, &[]))), super::super::float(call(VEHICLE_ENGINE, &with(my_vehicle, &[]))))
    } else {
        (0.0, 0.0)
    };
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
        ang_vx: w.x,
        ang_vy: w.y,
        ang_vz: w.z,
        model: call(super::super::id::MODEL, &with(me, &[]))[0],
        vehicle: my_vehicle_model,
        seat,
        flags,
        clock: {
            let h = super::super::int(call(super::super::id::CLOCK_HOURS, &[]));
            let m = super::super::int(call(super::super::id::CLOCK_MINUTES, &[]));
            let sec = super::super::int(call(CLOCK_SECONDS, &[]));
            if (0..24).contains(&h) && (0..60).contains(&m) && (0..60).contains(&sec) { (h * 3600 + m * 60 + sec) as u32 } else { proto::NO_CLOCK }
        },
        weather: call(WEATHER_NOW, &[])[0] as u32,
        weapon,
        aim_x: aim.x,
        aim_y: aim.y,
        aim_z: aim.z,
        shots,
        body: if body_health.is_finite() { body_health } else { 0.0 },
        engine: if engine_health.is_finite() { engine_health } else { 0.0 },
        health,
        wanted,
        moves,
        anim,
        guards,
        guard_model,
        doors,
        tyres,
        windows,
        time_ms: clock_ms(),
        room: call(sync::cmd::ROOM_KEY, &with(me, &[]))[0] as u32,
    };
    let numbers = [state.x, state.y, state.z, state.heading, state.speed, state.vx, state.vy, state.vz, state.pitch, state.roll, state.yaw, state.aim_x, state.aim_y, state.aim_z];
    if numbers.iter().all(|v| v.is_finite()) {
        shared().local = Some(state);
    }
    // 1.1.3B66: what this player is wearing, as a bag.
    send_worn(now);

    // The others: their latest state, and where to draw them: 1.1.3B51, a moment behind, between two of
    // their real states (smooth however their updates arrive), or ahead of the last when updates stop.
    // 1.1.3B57: how far behind is each player's own (from how steadily their states come).
    let (remotes, my_id, names, connected): (Vec<(u16, State, State)>, u16, HashMap<u16, String>, bool) = {
        let s = shared();
        let list = s
            .remotes
            .iter()
            .filter_map(|(id, r)| Some((*id, r.state?, sample(&r.history, now.checked_sub(r.timing.delay()).unwrap_or(now))?)))
            .collect();
        let names = s.remotes.iter().map(|(id, r)| (*id, r.name.clone())).collect();
        (list, s.my_id, names, s.status == Status::Connected)
    };
    // 1.1.3B55: a ping or shared waypoint asked for.
    let my_name = shared().config.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    sync::send_markers(me, my_id, &my_name);
    // 1.1.3B49: the room's clock and weather are the host's (the first to join).
    if share_world() && my_id != 0 {
        let host = host_of(my_id, remotes.iter().map(|r| r.0));
        if let Some((_, host_state, _)) = remotes.iter().find(|r| r.0 == host) {
            follow_world(host_state, &state);
        }
    }
    // 1.1.3B51: the radar.
    if show_radar() && connected {
        let h = radians(state.heading);
        let (sin, cos) = h.sin_cos();
        let mut dots: Vec<victory_core::menu::Dot> = remotes
            .iter()
            .filter(|(_, st, _)| st.moves & proto::MOVE_INVISIBLE == 0)
            .map(|(id, st, sm)| {
                let (dx, dy) = (sm.x - at.x, sm.y - at.y);
                let name = names.get(id).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("Player {id}"));
                victory_core::menu::Dot {
                    label: tag_text(&name, 0.0, st.health, st.wanted),
                    right: dx * cos + dy * sin,
                    ahead: -dx * sin + dy * cos,
                    driving: st.vehicle != 0,
                    marker: false,
                }
            })
            .collect();
        // 1.1.3B55: pings and shared waypoints.
        for m in sync::markers() {
            let (dx, dy) = (m.at.x - at.x, m.at.y - at.y);
            dots.push(victory_core::menu::Dot {
                label: if m.kind == proto::PING_WAYPOINT { format!("{}'s waypoint", m.name) } else { format!("{}'s ping", m.name) },
                right: dx * cos + dy * sin,
                ahead: -dx * sin + dy * cos,
                driving: false,
                marker: true,
            });
        }
        victory_core::menu::set_radar(Some(dots));
    }
    // 1.1.3B51: things spawned, shared both ways.
    spawns_frame(me, &remotes);
    // This frame's length, for pulling people along smoothly.
    let dt = super::super::float(call(super::super::id::FRAME_TIME, &[]));
    let dt = if dt.is_finite() && dt > 0.0 { dt.min(0.1) } else { 1.0 / 30.0 };
    let mut drawn: Vec<(u16, f32, bool, &'static str)> = Vec::new();
    let mut avatars = AVATARS.lock().unwrap_or_else(|e| e.into_inner());
    // Gone players' people and vehicles removed.
    let gone: Vec<u16> = avatars.keys().filter(|id| !remotes.iter().any(|r| r.0 == **id)).copied().collect();
    for id in gone {
        if let Some(a) = avatars.remove(&id) {
            remove_avatar(a, me);
        }
    }
    // 1.1.3B55: hits on this player from the others, taken.
    sync::take_hits(me, &avatars);
    // 1.1.3B61: their grenades, molotovs and rockets, thrown or fired here.
    sync::throw_others(&avatars);
    // 1.1.3B67: another player's chosen livery, put on their vehicle here.
    apply_looks(&avatars);
    // The vehicles other players drive here (a passenger rides in their driver's).
    let driven: Vec<(Thing, u64)> = avatars.values().filter(|a| exists(a.vehicle)).map(|a| (a.vehicle, a.vehicle_model)).collect();
    // 1.1.3B56: where each driver is (the others and this player), so a passenger waits for their driver's
    // vehicle rather than having a second one made where it will be.
    let drivers: Vec<(V3, u64)> = remotes
        .iter()
        .filter(|(_, _, sm)| sm.vehicle != 0 && sm.seat == -1)
        .map(|(_, _, sm)| (v3(sm.x, sm.y, sm.z), sm.vehicle))
        .chain((driving && seat == -1).then_some((at, my_vehicle_model)))
        .collect();
    let my_ride = vehicle_of(me);
    // 1.1.3B60: the shared world: which game makes the traffic here, this player's world things sent, the
    // others' drawn (not over a copy of a player's own vehicle).
    if connected {
        let taken: Vec<(V3, u64)> = avatars
            .values()
            .flat_map(|a| [(a.vehicle, a.vehicle_model), (a.parked, a.vehicle_model)])
            .filter(|(v, _)| exists(*v))
            .map(|(v, m)| (position(v), m))
            .collect();
        let others: Vec<(u16, f32)> = remotes.iter().map(|(id, _, sm)| (*id, length(minus(v3(sm.x, sm.y, sm.z), at)))).collect();
        let ours: Vec<Thing> = avatars.values().flat_map(|a| [a.person, a.vehicle, a.parked]).filter(|t| exists(*t)).collect();
        let host = host_of(my_id, names.keys().copied());
        world::frame(me, my_id, host, at, &others, &taken, &ours, wanted > 0, now, dt);
    } else {
        world::clear();
    }
    for (id, st, sm) in remotes {
        // 1.1.3B57: their person is drawn only within 400 m (and taken away past 450 m, unless this player
        // rides in their vehicle); further, they're on the radar.
        let metres = length(minus(v3(sm.x, sm.y, sm.z), at));
        if metres > proto::NEAR_METRES + 50.0 && avatars.get(&id).is_some_and(|a| !is(my_ride) || (a.vehicle != my_ride && a.parked != my_ride)) {
            if let Some(a) = avatars.remove(&id) {
                log(&format!("multiplayer: player {id} is {metres:.0} m away; their person is put away"));
                remove_avatar(a, me);
            }
        }
        if metres > proto::NEAR_METRES && !avatars.contains_key(&id) {
            drawn.push((id, 0.0, st.vehicle != 0, "far away"));
            continue;
        }
        let Some(a) = avatars.get_mut(&id) else {
            let mut making = MAKING.lock().unwrap_or_else(|e| e.into_inner());
            if !making.contains(&id) {
                making.push(id);
                JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::Avatar(id));
            }
            continue;
        };
        let dead_now = st.flags & proto::FLAG_DEAD != 0;
        let revived = a.dead && !dead_now;
        // 1.1.3B63: another character only once their model has stayed changed for 1.5 s (B62's log had a
        // person made again several times in 10 s).
        let changed = st.model != 0 && a.model != st.model && {
            match a.model_since {
                Some((m, t)) if m == st.model => now.duration_since(t) >= Duration::from_millis(1500),
                _ => {
                    a.model_since = Some((st.model, now));
                    false
                }
            }
        };
        if st.model == a.model {
            a.model_since = None;
        }
        if !exists(a.person) || changed || revived {
            // Gone from the game, they changed character, or they're back after dying: made again.
            log(&format!(
                "multiplayer: player {id}'s person made again ({})",
                if revived {
                    "they're back after dying".to_string()
                } else if exists(a.person) {
                    format!("they changed character: model {:#x} to {:#x}", a.model, st.model)
                } else {
                    "it was gone from the game".to_string()
                }
            ));
            if let Some(a) = avatars.remove(&id) {
                remove_avatar(a, me);
            }
            continue;
        }
        // 1.1.3B51: when they die, their person dies here too (and lies there until they're back).
        if dead_now {
            if !a.dead {
                a.dead = true;
                super::super::set(super::super::id::INVINCIBLE, a.person, false);
                super::super::set(super::super::id::CAN_BE_HURT, a.person, true);
                call(SET_HEALTH, &with(a.person, &[i(0), 0, 0, b(false), b(false)]));
                log(&format!("multiplayer: player {id} died"));
            }
            drawn.push((id, 0.0, false, "dead"));
            continue;
        }
        // Where they are: drawn a moment behind, between their real states.
        let should = v3(sm.x, sm.y, sm.z);
        // 1.1.3B49: a made thing can be left hidden (the game's own makes are, until shown), so twice a second
        // their person and vehicle are made sure to be shown.
        if a.shown.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500)) {
            a.shown = Some(now);
            for t in [a.person, a.vehicle] {
                if (a.invisible || a.waiting) && t == a.person {
                    continue;
                }
                if exists(t) && !yes(call(id::IS_VISIBLE, &with(t, &[]))) {
                    super::super::set(super::super::id::VISIBLE, t, true);
                    log(&format!("multiplayer: player {id}'s {} was hidden; shown", if t == a.person { "person" } else { "vehicle" }));
                }
            }
        }
        // 1.1.3B55: their moves, animation, invisibility, wreck and bodyguards; damage this player did to them.
        sync::apply(a, id, &st, now);
        // 1.1.3B57: in the room they're in (so an interior shows them).
        sync::match_room(a, &st, now);
        sync::hits(a, id, me, if driving { my_vehicle } else { [0, 0] }, shot_lately(now));
        let off = if st.vehicle != 0 {
            let off = ride(a, id, &sm, should, &driven, &drivers, (my_vehicle, my_vehicle_model), dt);
            vehicle_details(a, &st, now);
            sync::match_parts(a, &st, now);
            sync::steer(a, sm.yaw, sm.speed, now);
            off
        } else {
            walk(a, id, &sm, should, now, dt)
        };
        // 1.1.3B51: their weapon in their hands, and their shots fired from it.
        arm(a, id, &st);
        shoot(a, &st, me, now);
        let how = if st.vehicle != 0 {
            if exists(a.vehicle) { "their vehicle is here" } else if is(vehicle_of(a.person)) { "riding along" } else { "their vehicle isn't made yet" }
        } else if a.legs {
            "legs moving"
        } else if st.speed > 0.4 {
            "legs not moving"
        } else {
            "standing"
        };
        drawn.push((id, off, st.vehicle != 0, how));
    }
    // 1.1.3B61: how loud each player's voice is here, by how far they are.
    let gains: HashMap<u16, f32> = avatars
        .iter()
        .filter(|(_, a)| exists(a.person))
        .map(|(id, a)| (*id, voice::loudness(length(minus(position(a.person), at)))))
        .filter(|(_, g)| *g > 0.0)
        .collect();
    voice::set_gains(gains);
    let (talking, me_talking) = voice::talking();
    // 1.1.3B49: their names over their heads (drawn by the overlay), the nearest last so it's on top.
    if show_names() {
        let states: HashMap<u16, State> = shared().remotes.iter().filter_map(|(id, r)| r.state.map(|s| (*id, s))).collect();
        let mut tags: Vec<(f32, victory_core::menu::Tag)> = Vec::new();
        let mut camera_forward = None;
        for (id, a) in avatars.iter() {
            if !exists(a.person) || a.invisible || a.waiting {
                continue;
            }
            let body = position(a.person);
            let metres = length(minus(body, at));
            if !metres.is_finite() || metres > NAMES_WITHIN {
                continue;
            }
            let lift = if is(vehicle_of(a.person)) { 1.4 } else { 1.1 };
            if let Some((x, y)) = on_screen(v3(body.x, body.y, body.z + lift)) {
                let (health, wanted) = states.get(id).map_or((100, 0), |s| (s.health, s.wanted));
                let mut text = tag_text(names.get(id).map_or("", |n| n.as_str()), metres, health, wanted);
                if let Some(n) = worn_count(*id) {
                    text += &format!("  {n} pieces");
                }
                if talking.contains(id) {
                    text += "  (talking)";
                }
                tags.push((metres, victory_core::menu::Tag { text, x, y }));
            } else {
                let forward = camera_forward.get_or_insert_with(|| {
                    let rot = super::super::from_cells(&call(CAM_ROT, &[i(2)]));
                    camera_way(v3(0.0, 0.0, rot.z), camera_degrees())
                });
                if let Some((x, y)) = compass_edge(body.x - at.x, body.y - at.y, *forward) {
                    let name = names.get(id).map_or("Player", String::as_str);
                    tags.push((metres, victory_core::menu::Tag { text: format!("{name}  {metres:.0} m"), x, y }));
                }
            }
        }
        // 1.1.3B55: pings and shared waypoints over their spots.
        for m in sync::markers() {
            let metres = length(minus(m.at, at));
            if let Some((x, y)) = on_screen(v3(m.at.x, m.at.y, m.at.z + 1.0)) {
                tags.push((metres, victory_core::menu::Tag { text: sync::marker_text(&m, metres), x, y }));
            }
        }
        // 1.1.3B61: this player talking (N held), low in the middle.
        if me_talking {
            tags.push((0.0, victory_core::menu::Tag { text: "Talking".into(), x: 0.5, y: 0.9 }));
        }
        tags.sort_by(|a, b| b.0.total_cmp(&a.0));
        victory_core::menu::set_tags(tags.into_iter().map(|t| t.1).collect());
    }
    drop(avatars);
    diagnose(&drawn);
}

/// How much of the way to where they should be a person or vehicle is moved this frame: about a fifth of a
/// second to close a gap, never more than half of it in one frame.
pub(crate) fn pull(dt: f32) -> f32 {
    (dt * 5.0).clamp(0.05, 0.5)
}

/// A player in a vehicle: as a passenger in their driver's (another player's, or this player's own), or
/// driving their own, which is moved by the velocity it's given so its wheels turn and it leans.
fn ride(a: &mut Avatar, player: u16, st: &State, should: V3, driven: &[(Thing, u64)], drivers: &[(V3, u64)], mine: (Thing, u64), dt: f32) -> f32 {
    // 1.1.3B56: further at speed (they're drawn a moment behind, their driver's vehicle where it is).
    let reach = 8.0 + st.speed.clamp(0.0, 100.0) * 0.3;
    let near = |v: Thing| length(minus(position(v), should)) < reach;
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
        waiting(a, false);
        return length(minus(should, position(v)));
    }
    if st.seat != -1 && drivers.iter().any(|(at, model)| *model == st.vehicle && length(minus(*at, should)) < reach) {
        // 1.1.3B56: their driver's vehicle isn't here yet: they wait for it, hidden.
        if is(a.vehicle) {
            super::delete(a.vehicle);
            a.vehicle = [0, 0];
        }
        waiting(a, true);
        put_exact(a.person, should);
        return 0.0;
    }
    // 1.1.3B55: back into the vehicle they left parked here, when it's theirs again.
    if !exists(a.vehicle)
        && exists(a.parked)
        && call(super::super::id::MODEL, &with(a.parked, &[]))[0] == st.vehicle
        && length(minus(position(a.parked), should)) < 12.0
    {
        a.vehicle = a.parked;
        a.vehicle_model = st.vehicle;
        a.parked = [0, 0];
        a.entering_until = None;
    }
    if !exists(a.vehicle) || a.vehicle_model != st.vehicle {
        if exists(a.vehicle) {
            super::delete(a.vehicle);
        }
        a.vehicle = [0, 0];
        // Theirs is made (a job); meanwhile their person waits where they are (1.1.3B56: hidden, so nobody is
        // seen sitting in the air).
        waiting(a, true);
        put_exact(a.person, should);
        let mut making = MAKING_VEHICLE.lock().unwrap_or_else(|e| e.into_inner());
        let wait = VEHICLE_RETRY.lock().unwrap_or_else(|e| e.into_inner()).get(&player).is_some_and(|t| Instant::now() < *t);
        if !making.contains(&player) && !wait {
            making.push(player);
            JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::AvatarVehicle(player));
        }
        return 0.0;
    }
    let v = a.vehicle;
    // 1.1.3B56: one who waited (hidden, where the vehicle now is) is put straight in.
    let waited = a.waiting;
    waiting(a, false);
    if vehicle_of(a.person) != v {
        // 1.1.3B55: near it, their person gets in the game's own way (doors and all), given 3.5 s; else (or
        // after that) put in.
        let now = Instant::now();
        let near_it = length(minus(position(a.person), position(v))) < 6.0;
        match a.entering_until {
            None if near_it && !waited => {
                call(sync::cmd::ENTER_VEHICLE, &[a.person[0], a.person[1], v[0], v[1], i(3000), i(-1), f(2.0), 0]);
                a.entering_until = Some(now + Duration::from_millis(3500));
            }
            Some(t) if now < t => {}
            _ => {
                call(super::super::id::INTO_VEHICLE, &[a.person[0], a.person[1], v[0], v[1], i(-1)]);
                a.entering_until = None;
            }
        }
    } else {
        a.entering_until = None;
    }
    let cur = position(v);
    let off = minus(should, cur);
    let gap = length(off);
    if gap > SNAP_DRIVING {
        put_exact(v, should);
    } else if gap > NUDGE_DRIVING {
        // 1.1.3B49: pulled along too, so it keeps up even if the velocity it's given doesn't take.
        nudge(v, plus(cur, off, pull(dt)));
    }
    // 1.1.3B63: turned by a turning speed and moved by a speed, so the game's own physics carry it: its
    // wheels roll, its springs work and it settles on the ground. B62 and before set its rotation and its
    // whole velocity (up and down too) every frame, which held it off its springs and its wheels still:
    // it floated along. Its rotation is still set outright when far off (a crash, a flip, a teleport).
    let turn = rotation_turn();
    let cur_rot = super::super::from_cells(&call(super::super::id::ROTATION, &with(v, &[i(2)])));
    let tilt_off = angle_apart(cur_rot.x, st.pitch, turn).max(angle_apart(cur_rot.y, st.roll, turn));
    let yaw_off = signed_turn(cur_rot.z, st.yaw, turn);
    // 1.1.3B64: their turning speed (from their heading's change) given as well as the catch-up, so a car
    // turns with them rather than only after it's off (B63 turned late, then jumped round at 45 degrees).
    let now = Instant::now();
    // 1.1.3B65: what they sent (how fast their vehicle is turning) is used as it is; the estimate below (from
    // the heading's changes) only fills in when it's missing or too small to tell.
    let their_rate = if st.ang_vz.is_finite() && st.ang_vz.abs() > 0.02 {
        a.yaw_rate = st.ang_vz.clamp(-6.0, 6.0);
        a.yaw_was = Some((now, st.yaw));
        a.yaw_rate
    } else {
        match a.yaw_was {
            Some((t, y)) if now.duration_since(t).as_secs_f32() >= 0.03 => {
                let dt_yaw = now.duration_since(t).as_secs_f32();
                let r = signed_turn(y, st.yaw, turn) * std::f32::consts::TAU / turn / dt_yaw;
                a.yaw_rate = if r.is_finite() && dt_yaw < 0.5 { a.yaw_rate * 0.5 + r.clamp(-6.0, 6.0) * 0.5 } else { 0.0 };
                a.yaw_was = Some((now, st.yaw));
                a.yaw_rate
            }
            Some(_) => a.yaw_rate,
            None => {
                a.yaw_was = Some((now, st.yaw));
                0.0
            }
        }
    };
    // In the air (planes, helicopters, a jump): turned towards their tilt and heading smoothly (B63 held
    // planes level and jumped them round when they banked).
    let in_air = yes(call(IN_AIR, &with(v, &[])));
    if gap > SNAP_DRIVING || !yaw_off.is_finite() {
        blend_rotation(v, st, true, dt);
    } else if in_air {
        blend_rotation(v, st, false, dt);
    } else if tilt_off > turn / 8.0 || yaw_off.abs() > turn / 18.0 {
        blend_rotation(v, st, false, dt);
    } else {
        let [w0, w1] = cells(v3(0.0, 0.0, (their_rate + yaw_rate(yaw_off, turn)).clamp(-6.0, 6.0)));
        call(ANGULAR_VELOCITY, &with(v, &[w0, w1]));
    }
    let mut vel = drive_velocity(v3(st.vx, st.vy, st.vz), if gap > SNAP_DRIVING { V3::default() } else { off });
    // Up and down left to the springs and gravity, unless they're well above or below (a jump, a ramp, a drop).
    if off.z.abs() < 1.0 && st.vz.abs() < 3.0 {
        vel.z = super::super::from_cells(&call(SPEED_VECTOR, &with(v, &[b(false)]))).z;
    }
    // Its wheels turned at the speed it goes (the driver here would otherwise hold it braked), then the
    // whole velocity given.
    let ahead = super::super::from_cells(&call(super::super::id::FORWARD, &with(v, &[])));
    call(FORWARD_SPEED, &with(v, &[f(vel.x * ahead.x + vel.y * ahead.y + vel.z * ahead.z), b(false)]));
    call(HANDBRAKE, &with(v, &[b(false)]));
    set_velocity(v, vel);
    gap
}

/// A player on foot: their person walks, runs or sprints the way they go (the game's own walk, so their legs
/// move), sent on only when where they're heading or how fast changes; a gentle pull each frame keeps it on
/// them without stopping the walk; it stands and turns their way when they stop; put there at once when far.
///
/// 1.1.3B49: B47 sent the walk again five times a second, and each new walk starts from standing (Kerosene's
/// lab gives one 0.8 s to get going), so people stood still and then jumped. Now a walk is left to run.
fn walk(a: &mut Avatar, player: u16, st: &State, should: V3, now: Instant, dt: f32) -> f32 {
    waiting(a, false);
    // 1.1.3B56: thrown off or jumping out (they're falling over): out at once, to fall, not climbing out.
    let falling = st.moves & proto::MOVE_RAGDOLL != 0;
    if exists(a.vehicle) {
        // They got out: 1.1.3B55, their person climbs out (the game's own way, doors and all) and the vehicle
        // stays parked where they left it.
        if vehicle_of(a.person) == a.vehicle {
            get_out(a, a.vehicle, falling, should, now);
        }
        super::delete(a.parked);
        a.parked = a.vehicle;
        a.vehicle = [0, 0];
        a.exploded = false;
    } else if a.leaving_until.is_none() {
        // 1.1.3B56: out of whoever's vehicle they rode in, the same way (was: put out at once).
        let theirs = vehicle_of(a.person);
        if is(theirs) {
            get_out(a, theirs, falling, should, now);
        }
    }
    if exists(a.parked) && length(minus(position(a.parked), should)) > 200.0 {
        super::delete(a.parked);
        a.parked = [0, 0];
    }
    if a.leaving_until.is_some_and(|t| now < t) {
        return length(minus(should, position(a.person)));
    }
    a.leaving_until = None;
    if is(vehicle_of(a.person)) {
        // Out of whoever's vehicle they were in.
        call(id::CLEAR_TASKS, &with(a.person, &[b(true), b(false)]));
        put_exact(a.person, should);
        a.walking = false;
        return 0.0;
    }
    let cur = position(a.person);
    let off_by = minus(should, cur);
    let off = length(off_by);
    let flat_off = (off_by.x * off_by.x + off_by.y * off_by.y).sqrt();
    if off > SNAP_ON_FOOT {
        put_exact(a.person, should);
        call(id::SET_HEADING, &with(a.person, &[f(st.heading)]));
        a.walking = false;
        return off;
    }
    let ask = |n: u64| yes(call(n, &with(a.person, &[])));
    // 1.1.3B56: knocked over here (run into, a blast, or their own fall copied): left to fall and get up the
    // game's own way, then walked on.
    if ask(sync::cmd::RAGDOLLING) || ask(sync::cmd::GETTING_UP) {
        a.walking = false;
        a.steered = None;
        return off;
    }
    a.legs = ask(id::WALKING) || ask(id::RUNNING) || ask(id::SPRINTING);
    if st.speed > 0.4 {
        let ratio = f32::from_bits(call(MOVE_RATIO, &with(a.person, &[]))[0] as u32);
        let mut stats = WALK_STATS.lock().unwrap_or_else(|e| e.into_inner());
        let s = stats.entry(player).or_default();
        s.0 += 1;
        s.1 += u32::from(a.legs);
        s.2 += if ratio.is_finite() { ratio } else { 0.0 };
    }
    // 1.1.3B55: aiming, standing or walking, at where they aim.
    if sync::aim(a, st, should, now) {
        if off_by.x.hypot(off_by.y) > NUDGE_ON_FOOT {
            let k = pull(dt);
            nudge(a.person, v3(cur.x + off_by.x * k, cur.y + off_by.y * k, if off_by.z.abs() > 2.0 { should.z } else { cur.z }));
        }
        return off;
    }
    let moving = st.speed > 0.4;
    if moving || flat_off > 1.5 {
        let vel = if moving { v3(st.vx, st.vy, st.vz) } else { v3(off_by.x, off_by.y, 0.0) };
        let aim = walk_aim(should, vel);
        // 1.1.3B62: behind them (along the way they go): a pace faster until caught up.
        let behind = if moving { (off_by.x * st.vx + off_by.y * st.vy) / st.vx.hypot(st.vy).max(0.1) } else { 0.0 };
        let p = (pace(st.speed.max(if moving { 0.0 } else { flat_off })) + if behind > CATCH_UP_ON_FOOT { 1.0 } else { 0.0 }).min(3.0);
        // 1.1.3B62: a new walk (another way or pace) at most every half second, so one isn't cut short by
        // the next before it gets going.
        let since = |ms: u64| a.steered.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(ms));
        // 1.1.3B64: a new walk only when their way turns (25 degrees or more) or the walk nears its end; B63
        // started one whenever the point ahead moved 3 m, every half second at a run, each a small restart
        // (choppy). And moved by hand only when 4 m off (B63: 2.5 m, which a run often was).
        let towards = |p: V3| {
            let (dx, dy) = (p.x - cur.x, p.y - cur.y);
            let l = dx.hypot(dy).max(0.01);
            (dx / l, dy / l, l)
        };
        let (o, n) = (towards(a.aim), towards(aim));
        let turned = (o.0 * n.0 + o.1 * n.1 < 0.9 || o.2 < 4.0) && since(400);
        let paced = p != a.aim_pace && since(1000);
        let stale = since(3000);
        // (1.1.3B62: no longer sent again every second while the legs weren't seen moving: each new walk starts
        // from standing, so that kept them from ever getting going.)
        if !a.walking || paced || turned || stale {
            a.steered = Some(now);
            a.aim = aim;
            a.aim_pace = p;
            call(WALK_TO, &walk_args(a.person, aim, p));
            a.walking = true;
        }
        // The pull: along the ground only (the person keeps to the ground itself), only when well off.
        if flat_off > NUDGE_ON_FOOT {
            let k = pull(dt);
            nudge(a.person, v3(cur.x + off_by.x * k, cur.y + off_by.y * k, if off_by.z.abs() > 2.0 { should.z } else { cur.z }));
        }
    } else if a.walking {
        call(id::CLEAR_TASKS, &with(a.person, &[b(true), b(false)]));
        call(id::SET_HEADING, &with(a.person, &[f(st.heading)]));
        a.walking = false;
        a.steered = None;
    } else if flat_off > 0.3 {
        nudge(a.person, plus(cur, off_by, pull(dt)));
    }
    off
}

/// Their person out of a vehicle: climbing out the game's own way (given 1.8 s), or, falling, out at once
/// where they are.
fn get_out(a: &mut Avatar, v: Thing, falling: bool, should: V3, now: Instant) {
    if falling {
        call(id::CLEAR_TASKS, &with(a.person, &[b(true), b(false)]));
        put_exact(a.person, should);
        a.walking = false;
    } else {
        let mut any = [0u64; 4];
        call(sync::cmd::LEAVE_VEHICLE, &[a.person[0], a.person[1], v[0], v[1], 0, 0, 0, any.as_mut_ptr() as u64, 0]);
        a.leaving_until = Some(now + Duration::from_millis(1800));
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
    // Kept, deaf to the world (no fleeing or fighting of its own); it walks on the ground like anyone
    // (1.1.3B47: no longer frozen). 1.1.3B55: it can be hurt, with far more health than anything takes (topped
    // up each frame), so a hit on it is seen and sent to the player. 1.1.3B56: it falls over like anyone (hit
    // by a vehicle, a blast), though not from being walked into; and the ground is loaded around it wherever
    // it is, so it never drops through or hangs in the air.
    call(id::KEEP, &with(person, &[b(true), b(true)]));
    super::super::set(super::super::id::INVINCIBLE, person, false);
    super::super::set(super::super::id::CAN_BE_HURT, person, true);
    call(id::SET_MAX_HEALTH, &with(person, &[i(sync::AVATAR_HEALTH)]));
    call(super::super::id::SET_HEALTH, &with(person, &[i(sync::AVATAR_HEALTH), 0, 0, b(false), b(false)]));
    super::super::set(super::super::id::CAN_RAGDOLL, person, true);
    call(sync::cmd::RAGDOLL_FROM_PLAYER, &with(person, &[b(false)]));
    call(sync::cmd::LOAD_COLLISION, &with(person, &[b(true)]));
    call(BLOCK_EVENTS, &with(person, &[b(true)]));
    let avatar = Avatar { person, model: st.model, anim_seen: proto::NO_ANIM, ..Avatar::default() };
    AVATARS.lock().unwrap_or_else(|e| e.into_inner()).insert(player, avatar);
    done(format!("{name} is here"))
}

/// The job that makes the vehicle another player drives, and puts their person in its driver's seat.
pub(crate) fn make_avatar_vehicle(player: u16) -> String {
    let done = |line: String| {
        MAKING_VEHICLE.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| *p != player);
        line
    };
    // Until it's made, tried again no sooner than in five seconds.
    VEHICLE_RETRY.lock().unwrap_or_else(|e| e.into_inner()).insert(player, Instant::now() + Duration::from_secs(5));
    let Some(st) = shared().remotes.get(&player).and_then(|r| r.state) else { return done(String::new()) };
    if st.vehicle == 0 {
        return done(String::new());
    }
    if !load_model(st.vehicle, 6000) {
        log(&format!("multiplayer: player {player}'s vehicle model {:#018x} didn't say it loaded; making it anyway", st.vehicle));
    }
    let made = super::make_vehicle(st.vehicle, v3(st.x, st.y, st.z), st.heading);
    model_done(st.vehicle);
    let v = match made {
        Ok(v) if exists(v) => v,
        Ok(_) => {
            log(&format!("multiplayer: player {player}'s vehicle was made but is already gone"));
            return done(String::new());
        }
        Err(why) => {
            log(&format!("multiplayer: player {player}'s vehicle couldn't be made: {why}"));
            return done(String::new());
        }
    };
    call(id::KEEP, &with(v, &[b(true), b(true)]));
    super::super::set(super::super::id::INVINCIBLE, v, true);
    super::super::set(super::super::id::CAN_BE_HURT, v, false);
    call(super::super::id::ENGINE_ON, &with(v, &[b(true), b(true), b(false)]));
    // 1.1.3B56: the ground loaded around it wherever it is.
    call(sync::cmd::LOAD_COLLISION, &with(v, &[b(true)]));
    let mut avatars = AVATARS.lock().unwrap_or_else(|e| e.into_inner());
    match avatars.get_mut(&player) {
        Some(a) if exists(a.person) => {
            if exists(a.vehicle) {
                super::delete(a.vehicle);
            }
            a.vehicle = v;
            a.vehicle_model = st.vehicle;
            VEHICLE_RETRY.lock().unwrap_or_else(|e| e.into_inner()).remove(&player);
            // 1.1.3B55: near it, they get in themselves (in the frame); else they're put in (1.1.3B56: as is one
            // waiting for it, hidden where it is).
            if a.waiting || length(minus(position(a.person), position(v))) >= 6.0 {
                call(super::super::id::INTO_VEHICLE, &[a.person[0], a.person[1], v[0], v[1], i(-1)]);
            }
            log(&format!(
                "multiplayer: player {player}'s vehicle {:#018x} made ({})",
                st.vehicle,
                if yes(call(id::IS_VISIBLE, &with(v, &[]))) { "shown" } else { "hidden" }
            ));
        }
        _ => {
            super::delete(v);
        }
    }
    done(String::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn friend_compass_rotates_with_the_camera() {
        let north = super::v3(0.0, 1.0, 0.0);
        let east = super::v3(1.0, 0.0, 0.0);
        assert!(super::compass_edge(10.0, 0.0, north).unwrap().0 > 0.8);
        assert!(super::compass_edge(10.0, 0.0, east).unwrap().1 < 0.2);
        assert!(super::compass_edge(-10.0, 0.0, east).unwrap().1 > 0.8);
        assert!(super::compass_edge(0.0, 0.0, north).is_none());
    }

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
    fn states_are_placed_by_when_they_were_taken() {
        let mut t = Timing::default();
        assert_eq!(t.delay(), BEHIND);
        // Taken every 50 ms on their clock (near wrapping), arriving 30 ms later, one of them 60 ms late.
        let base = u32::MAX - 120;
        let mut placed = Vec::new();
        for n in 0..40u32 {
            let late = if n == 20 { 60.0 } else { 0.0 };
            placed.push(t.place(base.wrapping_add(n * 50), 1000.0 + f64::from(n) * 50.0 + 30.0 + late));
        }
        // The late one is placed where it belongs (not 60 ms later), across the clock's wrap, and in order.
        assert!((placed[20] - placed[19] - 50.0).abs() < 0.5, "{placed:?}");
        assert!(placed.windows(2).all(|w| w[1] > w[0]));
        // Steady states: drawn about one gap behind (at least 60 ms).
        let steady = t.delay().as_secs_f64() * 1000.0;
        assert!((60.0..=80.0).contains(&steady), "{steady}");
        // Uneven ones: drawn further behind, never more than 350 ms.
        for n in 40..80u32 {
            let late = f64::from((n * 37) % 90);
            t.place(base.wrapping_add(n * 50), 1000.0 + f64::from(n) * 50.0 + 30.0 + late);
        }
        let uneven = t.delay().as_secs_f64() * 1000.0;
        assert!(uneven > steady + 30.0 && uneven <= 350.0, "{uneven}");
    }

    #[test]
    fn rotation_units_come_from_the_heading() {
        // Heading 90 degrees (in radians); yaw in degrees or in radians.
        let h = std::f32::consts::FRAC_PI_2;
        assert_eq!(rotation_units(90.0, h), Some(true));
        assert_eq!(rotation_units(h, h), Some(false));
        // The game's yaw runs -180..180 while the heading runs 0..360.
        assert_eq!(rotation_units(-90.0, 3.0 * h), Some(true));
        // Facing north, either fits: not told.
        assert_eq!(rotation_units(0.0, 0.0), None);
        assert_eq!(rotation_units(f32::NAN, h), None);
    }

    #[test]
    fn vehicles_turn_most_of_the_way_and_all_of_it_when_far_off() {
        assert_eq!(turn_share(40.0, 360.0, 1.0 / 30.0), 1.0);
        let k = turn_share(5.0, 360.0, 1.0 / 30.0);
        assert!((k - 0.5).abs() < 1e-6);
        assert_eq!(turn_share(5.0, 360.0, 0.001), 0.25);
        assert_eq!(turn_share(0.1, std::f32::consts::TAU, 0.1), 0.7);
        assert!((angle_apart(179.0, -179.0, 360.0) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn vehicles_turn_the_short_way_at_a_turning_speed() {
        assert_eq!(signed_turn(350.0, 10.0, 360.0), 20.0);
        assert_eq!(signed_turn(10.0, 350.0, 360.0), -20.0);
        assert!((signed_turn(0.1, -0.1, std::f32::consts::TAU) + 0.2).abs() < 1e-5);
        assert!((yaw_rate(9.0, 360.0) - 9f32.to_radians() * 5.0).abs() < 1e-5);
        assert_eq!(yaw_rate(90.0, 360.0), 4.0);
        assert_eq!(yaw_rate(-90.0, 360.0), -4.0);
    }

    #[test]
    fn the_walk_is_given_its_speed_and_time_limit_in_one_slot() {
        let args = walk_args([7, 8], v3(1.0, 2.0, 3.0), 2.0);
        assert_eq!(args.len(), 12);
        assert_eq!(&args[..2], &[7, 8]);
        assert_eq!(args[2], u64::from(1.0f32.to_bits()) | u64::from(2.0f32.to_bits()) << 32);
        assert_eq!(f32::from_bits(args[3] as u32), 3.0);
        // As the game reads them: the speed at +0x20, the time limit (must be above 0) at +0x24.
        assert_eq!(f32::from_bits(args[4] as u32), 2.0);
        assert_eq!((args[4] >> 32) as i32, 20_000);
        assert_eq!(f32::from_bits((args[5] >> 32) as u32), 0.5);
        assert!(args[7..].iter().all(|c| *c == 0));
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
    fn others_are_drawn_between_their_states_a_moment_behind() {
        let t0 = Instant::now();
        let st = |x: f32, heading: f32| State { x, heading, vx: 10.0, ..State::default() };
        let mut h: VecDeque<(Instant, State)> = VecDeque::new();
        assert_eq!(sample(&h, t0), None);
        h.push_back((t0, st(0.0, 0.1)));
        h.push_back((t0 + Duration::from_millis(100), st(1.0, std::f32::consts::TAU - 0.1)));
        // Halfway between: halfway along, and the heading the short way round (through 0).
        let mid = sample(&h, t0 + Duration::from_millis(50)).unwrap();
        assert!((mid.x - 0.5).abs() < 1e-4);
        assert!(mid.heading.abs() < 1e-4 || (mid.heading - std::f32::consts::TAU).abs() < 1e-4, "{}", mid.heading);
        // Before the first: the first; after the last: ahead by its velocity, at most half a second.
        assert_eq!(sample(&h, t0.checked_sub(Duration::from_millis(10)).unwrap_or(t0)).unwrap().x, 0.0);
        let ahead = sample(&h, t0 + Duration::from_millis(300)).unwrap();
        assert!((ahead.x - 3.0).abs() < 1e-3);
        assert!((sample(&h, t0 + Duration::from_secs(5)).unwrap().x - 6.0).abs() < 1e-3);
        // A jump isn't slid across.
        h.push_back((t0 + Duration::from_millis(200), st(500.0, 0.0)));
        assert_eq!(sample(&h, t0 + Duration::from_millis(140)).unwrap().x, 1.0);
        assert_eq!(sample(&h, t0 + Duration::from_millis(160)).unwrap().x, 500.0);
    }

    #[test]
    fn shots_count_once_and_ignore_the_first_look_and_jumps() {
        assert_eq!(new_shots(None, 40), 0);
        assert_eq!(new_shots(Some(40), 42), 2);
        assert_eq!(new_shots(Some(65_535), 1), 2);
        assert_eq!(new_shots(Some(1), 30), 6);
        assert_eq!(new_shots(Some(1), 500), 0);
    }

    #[test]
    fn headings_and_camera_ways() {
        assert_eq!(radians(1.5), 1.5);
        assert!((radians(180.0) - std::f32::consts::PI).abs() < 1e-5);
        // Yaw 0 looks north (+y); 90 degrees west (-x); pitch up looks up.
        let north = camera_way(v3(0.0, 0.0, 0.0), true);
        assert!((north.y - 1.0).abs() < 1e-5);
        let west = camera_way(v3(0.0, 0.0, 90.0), true);
        assert!((west.x + 1.0).abs() < 1e-5);
        let west_rad = camera_way(v3(0.0, 0.0, std::f32::consts::FRAC_PI_2), false);
        assert!((west_rad.x + 1.0).abs() < 1e-5);
        assert!(camera_way(v3(45.0, 0.0, 0.0), true).z > 0.7);
        assert!((lerp_angle(350.0, 10.0, 0.5, 360.0) - 360.0).abs() < 1e-3);
    }

    #[test]
    fn names_say_how_far_once_far() {
        assert_eq!(tag_text("Jamie", 12.0, 100, 0), "Jamie");
        assert_eq!(tag_text(" Jamie ", 120.4, 100, 0), "Jamie  120 m");
        assert_eq!(tag_text("", 3.0, 100, 0), "Player");
        assert_eq!(tag_text("Bo", 60.0, 45, 2), "Bo  45%  ★★  60 m");
    }

    #[test]
    fn the_room_follows_the_first_to_join_and_clocks_wrap_at_midnight() {
        assert_eq!(host_of(5, [3, 9].into_iter()), 3);
        assert_eq!(host_of(2, [3, 9].into_iter()), 2);
        assert_eq!(host_of(0, std::iter::empty()), 0);
        assert_eq!(clock_gap(10, 86_390), 20);
        assert_eq!(clock_gap(3600, 7200), 3600);
        assert_eq!(clock_gap(0, 43_200), 43_200);
        assert_eq!((pull(0.0), pull(1.0 / 60.0), pull(1.0)), (0.05, 5.0 / 60.0, 0.5));
        // Standing: aimed where they are; running at 6 m/s along x: 2.5 s ahead.
        let at = v3(1.0, 2.0, 3.0);
        assert_eq!(walk_aim(at, v3(0.1, 0.0, 0.0)), at);
        let ahead = walk_aim(at, v3(6.0, 0.0, 0.0));
        assert!((ahead.x - 16.0).abs() < 1e-4 && ahead.y == 2.0 && ahead.z == 3.0);
    }

    #[test]
    fn an_install_key_reads_back_and_bad_ones_are_refused() {
        let k = fresh_key();
        let hex: String = k.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(parse_key(&hex), Some(k));
        assert_ne!(fresh_key(), k);
        assert_eq!(parse_key("00000000000000000000000000000000"), None);
        assert_eq!(parse_key("abc"), None);
        assert_eq!(parse_key("zz000000000000000000000000000000"), None);
    }

    #[test]
    fn kicks_and_bans_keep_a_player_out_and_other_refusals_retry() {
        assert!(put_off("Kicked: be nice") && put_off("Banned: griefing") && put_off("Banned until 2026-12-08 13:00 UTC: x"));
        assert!(!put_off("The server is full (32 players)") && !put_off("Not joined: joining again") && !put_off("This server is whitelisted: ask an admin to add Jamie"));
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
        let cfg = Config { server: server.local_addr().unwrap().to_string(), name: "Test".into(), password: String::new(), key: [9; 16] };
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
