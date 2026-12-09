//! OdysseyVI multiplayer: the messages between the trainer and the multiplayer server (OdysseyVI 1.1.3B46).
//!
//! Shared word for word by the trainer (`victory-loader`, trainer builds) and the server (`server/`), which
//! includes this file. Plain UDP datagrams, little-endian, each one message:
//!
//! ```text
//! "OVMP" | version (u8) | kind (u8) | body
//! ```
//!
//! A text is a length byte and that many bytes (printable ASCII only, cut to its limit). Nothing here
//! talks to any of the game's own online services: only to the server the players chose.
//!
//! How a session goes: the trainer sends [`Msg::Hello`] (its player's name) about once a second until the
//! server answers [`Msg::Welcome`] (its player number) or [`Msg::Refused`]. Then it sends its player's
//! [`State`] 20 times a second; the server passes each one on at once to everyone else on the server
//! ([`Msg::Other`]), and sends its [`Msg::Roster`] (numbers and names) every second and whenever
//! someone comes or goes. Since version 5 (1.1.3B52) a server is one game of up to [`MAX_PLAYERS`]; there
//! are no rooms. [`Msg::Ping`] / [`Msg::Pong`] keep the line open and measure the delay. A
//! player the server hasn't heard from for [`TIMEOUT_SECS`] is dropped; [`Msg::Bye`] leaves at once.
//!
//! The server list (version 5): anyone may ask a server about itself ([`Msg::InfoQuery`], answered with
//! [`Msg::Info`]: its name and how many are playing). Each server tells the list host ([`LIST_HOST`]) about
//! itself every 20 seconds ([`Msg::Announce`]); the launcher asks the list host for every server it knows
//! ([`Msg::ListQuery`], answered with [`Msg::List`], 16 servers to a datagram), then asks each one about
//! itself, which gives the delay too.
//!
//! Version 4 (1.1.3B51) adds room events ([`Event`]: chat lines, things spawned, spawns cleared): a trainer
//! sends [`Msg::Event`] (three times, to get through a lost datagram) and the server passes it on to the rest
//! of the room as [`Msg::Relay`] with the sender's number filled in. Each player numbers their events, so
//! the copies are recognised and used once.

/// The first four bytes of every message.
pub const MAGIC: [u8; 4] = *b"OVMP";
/// The protocol's version: a server and trainer of different versions refuse each other. 2 (1.1.3B47):
/// states carry velocity and the vehicle's tilt, so the others' walking and driving can be drawn. 3
/// (1.1.3B49): states carry the game clock and weather, so the room shares one time of day. 4 (1.1.3B51):
/// states carry the weapon, where it's aimed, shots fired and the vehicle's condition; room events. 5
/// (1.1.3B52): one game of 32 a server (no rooms), and the server list. 6 (1.1.3B55): states carry health,
/// wanted level, moves, the animation playing and bodyguards; hits and pings as events. 7 (1.1.3B56): states
/// carry their vehicle's doors, tyres and windows, and the parachute and reload moves. 8 (1.1.3B57): states
/// carry when they were taken (the sender's clock) and the room they're in; the server sends far players less
/// often and settles two players in one seat. 9 (1.1.3B59): a hello carries the player's own key (their lasting
/// identity) and the server's password; players' pings and admins' commands go to the players; a server says
/// whether it has a password. 10 (1.1.3B60): the shared world: each player's game sends the cars and people it
/// made (traffic, pedestrians, police) and the others draw them; kills and wrecks of them go back. 11
/// (1.1.3B61): thrown and launched weapons (where each left the hand, how fast); voice; server scripts.
/// 12 (1.1.3B65): state bags (a player's or their world things' data, kept by the server and passed on)
/// and scripts' own events from a player's game.
pub const VERSION: u8 = 12;
/// The most world things in one datagram, and how far from their owner they're shared (1.1.3B60).
pub const WORLD_CHUNK: usize = 12;
pub const WORLD_METRES: f32 = 150.0;
/// World things: a vehicle or a person; flags: dead or wrecked, has a driver (1.1.3B60).
pub const WORLD_VEHICLE: u8 = 1;
pub const WORLD_PERSON: u8 = 2;
pub const WORLD_DEAD: u8 = 1;
pub const WORLD_DRIVEN: u8 = 2;
/// A host-owned mission entity. Only the host can change its authoritative health.
pub const WORLD_STORY: u8 = 4;
/// A police model on foot or at the wheel, prioritised during chases.
pub const WORLD_LAW: u8 = 8;
/// What a player did to another's world thing (1.1.3B60).
pub const WORLD_KILLED: u8 = 1;
/// 1.1.3B65: what a state bag belongs to: the player themselves, or one of their world things (by id).
pub const DATA_PLAYER: u8 = 0;
pub const DATA_ENTITY: u8 = 1;
/// The most bytes in a state bag's key, and in its value.
pub const DATA_MAX: usize = 96;
/// Within this many metres of a player, the others' states go to them in full; further, a few a second
/// (1.1.3B57). Their people are drawn within it too.
pub const NEAR_METRES: f32 = 400.0;
/// 1.1.3B61: how far a player's voice carries, and the most bytes in one piece of it.
pub const VOICE_METRES: f32 = 50.0;
pub const VOICE_MAX: usize = 400;
/// How often a far player's state is sent on, in milliseconds (1.1.3B57).
pub const FAR_EVERY_MS: u64 = 500;
/// Two players in the same seat of the same model this close (metres) are in one vehicle (1.1.3B57).
pub const SAME_SEAT_METRES: f32 = 1.5;
/// The server's port unless set otherwise.
pub const PORT: u16 = 7788;

/// Format a manual server address for UDP. IPv6 ports require brackets.
pub fn endpoint(text: &str) -> String {
    let value = text.trim();
    if value.parse::<std::net::SocketAddr>().is_ok() { return value.into(); }
    let literal = value.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(value);
    if let Ok(ip) = literal.parse::<std::net::Ipv6Addr>() { return format!("[{ip}]:{PORT}"); }
    if value.contains(':') { value.into() } else { format!("{value}:{PORT}") }
}
/// The most players on one server.
pub const MAX_PLAYERS: usize = 32;
/// Where every server tells the server list about itself, and where the launcher asks for it (the
/// OdysseyVI project's own list host).
pub const LIST_HOST: &str = "141.98.157.46:7788";
/// Seconds between a server's announcements, and how long the list keeps a server it hasn't heard from.
pub const ANNOUNCE_SECS: u64 = 20;
pub const LISTED_SECS: u64 = 70;
/// The most servers in one list datagram, and the longest server name.
pub const LIST_CHUNK: usize = 16;
pub const SERVER_NAME_MAX: usize = 32;
/// The longest player name.
pub const NAME_MAX: usize = 24;
/// The longest chat line.
pub const CHAT_MAX: usize = 120;
/// Seconds without a word before a player is dropped.
pub const TIMEOUT_SECS: u64 = 10;
/// The biggest message: a full roster or a full list datagram, whichever is bigger.
const ROSTER_LEN: usize = 6 + 1 + MAX_PLAYERS * (2 + 1 + NAME_MAX);
const LIST_LEN: usize = 6 + 8 + 1 + LIST_CHUNK * (4 + 2 + 1 + SERVER_NAME_MAX + 1 + 1);
pub const MAX_DATAGRAM: usize = if ROSTER_LEN > LIST_LEN { ROSTER_LEN } else { LIST_LEN };

/// A server in the list: where (its IPv4 address and port; 0.0.0.0 is the list host itself), its name,
/// and how many are playing of how many it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub ip: [u8; 4],
    pub port: u16,
    pub name: String,
    pub players: u8,
    pub max: u8,
}

/// One player's character as the others draw it. In a vehicle, the position, heading, velocity and
/// rotation are the vehicle's.

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct State {
    /// The player's number (filled in by the server; the trainer's own is ignored).
    pub id: u16,
    /// Counts up with each state sent (older ones that arrive late are dropped).
    pub seq: u32,
    /// Where on the whole map, in metres.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Which way they face, in radians.
    pub heading: f32,
    /// How fast they move, in metres a second.
    pub speed: f32,
    /// Which way and how fast, in metres a second (version 2).
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    /// The vehicle's rotation (pitch, roll, yaw) in the game's rotation units, as it gives them (version 2).
    pub pitch: f32,
    pub roll: f32,
    pub yaw: f32,
    /// 1.1.3B65: how fast that rotation is changing, in radians a second (pitch, roll, yaw). Sent rather than
    /// worked out from the heading's changes, which comes a state late and turns noisy when states are late.
    pub ang_vx: f32,
    pub ang_vy: f32,
    pub ang_vz: f32,
    /// Their character's model key (64-bit).
    pub model: u64,
    /// The model key of the vehicle they're in, 0 for none.
    pub vehicle: u64,
    /// Their seat in it (-1 the driver's), -2 when not in one.
    pub seat: i8,
    /// [`FLAG_DEAD`], [`FLAG_AIMING`], [`FLAG_SHOOTING`].
    pub flags: u8,
    /// The game clock, in seconds since midnight; [`NO_CLOCK`] when not known (version 3).
    pub clock: u32,
    /// The weather's name hash; 0 when not known (version 3).
    pub weather: u32,
    /// The weapon in their hands (its hash), 0 for none (version 4).
    pub weapon: u32,
    /// Where they aim, on the whole map (version 4).
    pub aim_x: f32,
    pub aim_y: f32,
    pub aim_z: f32,
    /// Shots fired so far, counting up (wrapping) (version 4).
    pub shots: u16,
    /// Their vehicle's body and engine condition (the game's figures, 1000 when new), 0 when not in one
    /// (version 4).
    pub body: f32,
    pub engine: f32,
    /// Health, 0-100 (version 6).
    pub health: u8,
    /// Wanted level, 0-5 (version 6).
    pub wanted: u8,
    /// What they're doing ([`MOVE_JUMPING`] and the rest) (version 6).
    pub moves: u16,
    /// The trainer animation playing on them (its number), [`NO_ANIM`] for none (version 6).
    pub anim: u16,
    /// Their bodyguards: how many, and their model (version 6).
    pub guards: u8,
    pub guard_model: u64,
    /// Their vehicle's doors fully open, tyres burst and windows broken, a bit each by the game's numbers
    /// (doors 0-5, tyres 0-5, windows 0-7); 0 when not in one (version 7).
    pub doors: u8,
    pub tyres: u8,
    pub windows: u8,
    /// When this state was taken, in milliseconds on the sender's own clock (wrapping) (version 8).
    pub time_ms: u32,
    /// The interior room they're in (its key), 0 for none (version 8).
    pub room: u32,
}

pub const NO_ANIM: u16 = u16::MAX;
pub const MOVE_JUMPING: u16 = 1;
pub const MOVE_CLIMBING: u16 = 2;
pub const MOVE_SWIMMING: u16 = 4;
pub const MOVE_DIVING: u16 = 8;
pub const MOVE_RAGDOLL: u16 = 16;
pub const MOVE_FREEFALL: u16 = 32;
pub const MOVE_ENTERING: u16 = 64;
pub const MOVE_MELEE: u16 = 128;
pub const MOVE_INVISIBLE: u16 = 256;
pub const MOVE_GOD: u16 = 512;
pub const MOVE_EXPLOSIVE: u16 = 1024;
pub const MOVE_WRECKED: u16 = 2048;
/// Their parachute is open (version 7).
pub const MOVE_PARACHUTE: u16 = 4096;
/// Reloading their weapon (version 7).
pub const MOVE_RELOADING: u16 = 8192;

/// No clock in a state.
pub const NO_CLOCK: u32 = u32::MAX;

pub const FLAG_DEAD: u8 = 1;
pub const FLAG_AIMING: u8 = 2;
pub const FLAG_SHOOTING: u8 = 4;

const STATE_LEN: usize = 2 + 4 + 4 * 14 + 8 + 8 + 1 + 1 + 4 + 4 + 4 + 4 * 3 + 2 + 4 * 2 + 1 + 1 + 2 + 2 + 1 + 8 + 3 + 4 + 4;

/// Something that happens once in a room (version 4).
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// A chat line.
    Chat(String),
    /// A vehicle (`kind` [`SPAWN_VEHICLE`]) or person ([`SPAWN_PERSON`]) spawned with the trainer, where.
    Spawn { kind: u8, model: u64, x: f32, y: f32, z: f32, heading: f32 },
    /// Everything this player spawned is gone.
    Unspawn,
    /// This player hurt player `target` (melee, a vehicle, anything but a bullet) by `amount` (version 6).
    Hit { target: u16, amount: u16 },
    /// 1.1.3B60: this player killed or wrecked ([`WORLD_KILLED`]) world thing `id` of player `owner` (version 10).
    WorldHit { owner: u16, id: u16, kind: u8 },
    /// 1.1.3B61: a grenade, molotov, sticky bomb or rocket this player threw or fired: where it was just after
    /// leaving them and its velocity, so each game throws the same one on the same arc (version 11).
    Throw { weapon: u32, x: f32, y: f32, z: f32, vx: f32, vy: f32, vz: f32 },
    /// A marker: a ping where they pointed ([`PING_HERE`]) or their map waypoint ([`PING_WAYPOINT`])
    /// (version 6).
    Ping { kind: u8, x: f32, y: f32, z: f32 },
    /// 1.1.3B65: a script's own event: `kind` names it and `text` carries anything (a JSON line, usually),
    /// passed to the others and to the server's scripts (version 12).
    Custom { kind: String, text: String },
}

pub const PING_HERE: u8 = 0;
pub const PING_WAYPOINT: u8 = 1;

pub const SPAWN_VEHICLE: u8 = 1;
pub const SPAWN_PERSON: u8 = 2;

/// A room event: who it's from (filled in by the server), their count of events (each new one is higher),
/// and what.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub from: u16,
    pub n: u32,
    pub what: What,
}

/// A chat line as it is sent: printable ASCII and spaces, trimmed, at most [`CHAT_MAX`] bytes.
pub fn clean_chat(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(CHAT_MAX).collect::<String>().trim().to_string()
}

/// One message.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// Trainer -> server: join as this name. `game` is the game's build stamp (0: unknown). `key`: this
    /// install's own random key, kept for good (the server knows the player by it); `password`: the server's,
    /// when it has one (version 9).
    Hello { name: String, game: u32, key: [u8; 16], password: String },
    /// Server -> trainer: joined, as this player number; how many are in the room.
    Welcome { id: u16, players: u8 },
    /// Server -> trainer: not joined, and why.
    Refused { reason: String },
    /// Trainer -> server: my character now.
    State(State),
    /// Server -> trainer: another player's character now.
    Other(State),
    /// Server -> trainer: who is in the room (numbers and names).
    Roster(Vec<(u16, String)>),
    /// Trainer -> server: leaving.
    Bye,
    /// Either way: keep the line open; answered with the same number.
    Ping(u64),
    Pong(u64),
    /// Trainer -> server: something happened (version 4).
    Event(Event),
    /// Server -> trainer: something happened to another player (version 4).
    Relay(Event),
    /// Anyone -> server: tell me about yourself (answered with the same number) (version 5).
    InfoQuery(u64),
    /// Server -> anyone: its name and players (version 5).
    Info { t: u64, name: String, players: u8, max: u8, locked: bool },
    /// Server -> list host: I'm here, on this port (version 5).
    Announce { name: String, port: u16, players: u8, max: u8 },
    /// Launcher -> list host: every server you know (version 5).
    ListQuery(u64),
    /// List host -> launcher: some of them (up to [`LIST_CHUNK`]; several datagrams for more).
    List { t: u64, servers: Vec<Listed> },
    /// Server -> trainer: the seat this player is in is player `by`'s, who was in it first: move (version 8).
    SeatTaken { by: u16 },
    /// Server -> trainer: each player's delay in ms, for the scoreboard (version 9).
    Pings(Vec<(u16, u16)>),
    /// Server -> trainer: an admin's command for this player ([`ADMIN_TELEPORT`] and the rest) (version 9).
    Admin { kind: u8, x: f32, y: f32, z: f32 },
    /// Trainer -> server, server -> trainer: world things a player's game made, near them (`from` is filled
    /// in by the server) (version 10).
    World { from: u16, things: Vec<WorldThing> },
    /// 1.1.3B61: 40 ms of a player's voice (squeezed), counted, to the players near them (`from` 0 from the
    /// player; the server puts theirs in).
    Voice { from: u16, seq: u16, data: Vec<u8> },
    /// 1.1.3B65: one state bag of a player (a key and its value), set by a script or the server and kept
    /// by the server, which passes it to the others (`from` 0 from the player; the server fills in theirs)
    /// (version 12).
    Data { from: u16, scope: u8, ent: u16, key: String, value: String },
}

/// 1.1.3B60: one world thing (a car or a person the game made) as its owner's game has it.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct WorldThing {
    /// Its number in its owner's game (kept while it lives there).
    pub id: u16,
    pub kind: u8,
    pub flags: u8,
    /// Health, 0-100.
    pub health: u8,
    pub model: u64,
    /// A vehicle's driver's model (0: none).
    pub driver: u64,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub pitch: f32,
    pub roll: f32,
}

pub const ADMIN_TELEPORT: u8 = 1;
pub const ADMIN_FREEZE: u8 = 2;
pub const ADMIN_UNFREEZE: u8 = 3;
pub const ADMIN_HEAL: u8 = 4;

const HELLO: u8 = 1;
const WELCOME: u8 = 2;
const REFUSED: u8 = 3;
const STATE: u8 = 4;
const OTHER: u8 = 5;
const ROSTER: u8 = 6;
const BYE: u8 = 7;
const PING: u8 = 8;
const PONG: u8 = 9;
const EVENT: u8 = 10;
const RELAY: u8 = 11;
const INFO_QUERY: u8 = 12;
const INFO: u8 = 13;
const ANNOUNCE: u8 = 14;
const LIST_QUERY: u8 = 15;
const LIST: u8 = 16;
const SEAT_TAKEN: u8 = 17;
const PINGS: u8 = 18;
const ADMIN: u8 = 19;
const WORLD: u8 = 20;
const VOICE: u8 = 21;
const DATA: u8 = 22;

/// A server's name as it is sent: printable ASCII and spaces, trimmed, at most [`SERVER_NAME_MAX`] bytes;
/// "OdysseyVI server" when that leaves nothing.
pub fn clean_server_name(text: &str) -> String {
    let t = text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(SERVER_NAME_MAX).collect::<String>().trim().to_string();
    if t.is_empty() { "OdysseyVI server".to_string() } else { t }
}

fn put_server_name(out: &mut Vec<u8>, text: &str) {
    let t = clean_server_name(text);
    out.push(t.len() as u8);
    out.extend_from_slice(t.as_bytes());
}
const WHAT_CHAT: u8 = 1;
const WHAT_SPAWN: u8 = 2;
const WHAT_UNSPAWN: u8 = 3;
const WHAT_HIT: u8 = 4;
const WHAT_PING: u8 = 5;
const WHAT_WORLD_HIT: u8 = 6;
const WHAT_THROW: u8 = 7;
const WHAT_CUSTOM: u8 = 8;

fn put_event(out: &mut Vec<u8>, e: &Event) {
    out.extend_from_slice(&e.from.to_le_bytes());
    out.extend_from_slice(&e.n.to_le_bytes());
    match &e.what {
        What::Chat(text) => {
            out.push(WHAT_CHAT);
            let t = clean_chat(text);
            out.push(t.len() as u8);
            out.extend_from_slice(t.as_bytes());
        }
        What::Spawn { kind, model, x, y, z, heading } => {
            out.push(WHAT_SPAWN);
            out.push(*kind);
            out.extend_from_slice(&model.to_le_bytes());
            for v in [*x, *y, *z, *heading] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        What::Unspawn => out.push(WHAT_UNSPAWN),
        What::Hit { target, amount } => {
            out.push(WHAT_HIT);
            out.extend_from_slice(&target.to_le_bytes());
            out.extend_from_slice(&amount.to_le_bytes());
        }
        What::Throw { weapon, x, y, z, vx, vy, vz } => {
            out.push(WHAT_THROW);
            out.extend_from_slice(&weapon.to_le_bytes());
            for v in [*x, *y, *z, *vx, *vy, *vz] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        What::WorldHit { owner, id, kind } => {
            out.push(WHAT_WORLD_HIT);
            out.extend_from_slice(&owner.to_le_bytes());
            out.extend_from_slice(&id.to_le_bytes());
            out.push(*kind);
        }
        What::Ping { kind, x, y, z } => {
            out.push(WHAT_PING);
            out.push(*kind);
            for v in [*x, *y, *z] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        What::Custom { kind, text } => {
            out.push(WHAT_CUSTOM);
            put_bag(out, kind);
            put_bag(out, text);
        }
    }
}

/// A name or room code as it is sent: printable ASCII, trimmed, at most [`NAME_MAX`] bytes.
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(NAME_MAX).collect::<String>().trim().to_string()
}

/// 1.1.3B65: a state bag's key or value as it is sent: printable ASCII and spaces, trimmed, at most
/// [`DATA_MAX`] bytes.
pub fn clean_bag(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(DATA_MAX).collect::<String>().trim().to_string()
}

fn put_bag(out: &mut Vec<u8>, text: &str) {
    let t = clean_bag(text);
    out.push(t.len() as u8);
    out.extend_from_slice(t.as_bytes());
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    let t = clean(text);
    out.push(t.len() as u8);
    out.extend_from_slice(t.as_bytes());
}

fn put_state(out: &mut Vec<u8>, s: &State) {
    out.extend_from_slice(&s.id.to_le_bytes());
    out.extend_from_slice(&s.seq.to_le_bytes());
    for v in [s.x, s.y, s.z, s.heading, s.speed, s.vx, s.vy, s.vz, s.pitch, s.roll, s.yaw, s.ang_vx, s.ang_vy, s.ang_vz] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&s.model.to_le_bytes());
    out.extend_from_slice(&s.vehicle.to_le_bytes());
    out.push(s.seat as u8);
    out.push(s.flags);
    out.extend_from_slice(&s.clock.to_le_bytes());
    out.extend_from_slice(&s.weather.to_le_bytes());
    out.extend_from_slice(&s.weapon.to_le_bytes());
    for v in [s.aim_x, s.aim_y, s.aim_z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&s.shots.to_le_bytes());
    out.extend_from_slice(&s.body.to_le_bytes());
    out.extend_from_slice(&s.engine.to_le_bytes());
    out.push(s.health);
    out.push(s.wanted);
    out.extend_from_slice(&s.moves.to_le_bytes());
    out.extend_from_slice(&s.anim.to_le_bytes());
    out.push(s.guards);
    out.extend_from_slice(&s.guard_model.to_le_bytes());
    out.push(s.doors);
    out.push(s.tyres);
    out.push(s.windows);
    out.extend_from_slice(&s.time_ms.to_le_bytes());
    out.extend_from_slice(&s.room.to_le_bytes());
}

impl Msg {
    /// The datagram for this message.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(&MAGIC);
        out.push(VERSION);
        match self {
            Msg::Hello { name, game, key, password } => {
                out.push(HELLO);
                put_text(&mut out, name);
                out.extend_from_slice(&game.to_le_bytes());
                out.extend_from_slice(key);
                put_text(&mut out, password);
            }
            Msg::Welcome { id, players } => {
                out.push(WELCOME);
                out.extend_from_slice(&id.to_le_bytes());
                out.push(*players);
            }
            Msg::Refused { reason } => {
                out.push(REFUSED);
                let r: String = reason.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(200).collect();
                out.push(r.len() as u8);
                out.extend_from_slice(r.as_bytes());
            }
            Msg::State(s) => {
                out.push(STATE);
                put_state(&mut out, s);
            }
            Msg::Other(s) => {
                out.push(OTHER);
                put_state(&mut out, s);
            }
            Msg::Roster(players) => {
                out.push(ROSTER);
                let n = players.len().min(MAX_PLAYERS);
                out.push(n as u8);
                for (id, name) in &players[..n] {
                    out.extend_from_slice(&id.to_le_bytes());
                    put_text(&mut out, name);
                }
            }
            Msg::Bye => out.push(BYE),
            Msg::Ping(t) => {
                out.push(PING);
                out.extend_from_slice(&t.to_le_bytes());
            }
            Msg::Pong(t) => {
                out.push(PONG);
                out.extend_from_slice(&t.to_le_bytes());
            }
            Msg::Event(e) => {
                out.push(EVENT);
                put_event(&mut out, e);
            }
            Msg::Relay(e) => {
                out.push(RELAY);
                put_event(&mut out, e);
            }
            Msg::InfoQuery(t) => {
                out.push(INFO_QUERY);
                out.extend_from_slice(&t.to_le_bytes());
            }
            Msg::Info { t, name, players, max, locked } => {
                out.push(INFO);
                out.extend_from_slice(&t.to_le_bytes());
                put_server_name(&mut out, name);
                out.push(*players);
                out.push(*max);
                out.push(u8::from(*locked));
            }
            Msg::Announce { name, port, players, max } => {
                out.push(ANNOUNCE);
                put_server_name(&mut out, name);
                out.extend_from_slice(&port.to_le_bytes());
                out.push(*players);
                out.push(*max);
            }
            Msg::ListQuery(t) => {
                out.push(LIST_QUERY);
                out.extend_from_slice(&t.to_le_bytes());
            }
            Msg::SeatTaken { by } => {
                out.push(SEAT_TAKEN);
                out.extend_from_slice(&by.to_le_bytes());
            }
            Msg::Pings(list) => {
                out.push(PINGS);
                let n = list.len().min(MAX_PLAYERS);
                out.push(n as u8);
                for (id, ms) in &list[..n] {
                    out.extend_from_slice(&id.to_le_bytes());
                    out.extend_from_slice(&ms.to_le_bytes());
                }
            }
            Msg::World { from, things } => {
                out.push(WORLD);
                out.extend_from_slice(&from.to_le_bytes());
                let n = things.len().min(WORLD_CHUNK);
                out.push(n as u8);
                for t in &things[..n] {
                    out.extend_from_slice(&t.id.to_le_bytes());
                    out.extend_from_slice(&[t.kind, t.flags, t.health]);
                    out.extend_from_slice(&t.model.to_le_bytes());
                    out.extend_from_slice(&t.driver.to_le_bytes());
                    for v in [t.x, t.y, t.z, t.heading, t.vx, t.vy, t.vz, t.pitch, t.roll] {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                }
            }
            Msg::Voice { from, seq, data } => {
                out.push(VOICE);
                out.extend_from_slice(&from.to_le_bytes());
                out.extend_from_slice(&seq.to_le_bytes());
                let n = data.len().min(VOICE_MAX);
                out.extend_from_slice(&(n as u16).to_le_bytes());
                out.extend_from_slice(&data[..n]);
            }
            Msg::Data { from, scope, ent, key, value } => {
                out.push(DATA);
                out.extend_from_slice(&from.to_le_bytes());
                out.push(*scope);
                out.extend_from_slice(&ent.to_le_bytes());
                put_bag(&mut out, key);
                put_bag(&mut out, value);
            }
            Msg::Admin { kind, x, y, z } => {
                out.push(ADMIN);
                out.push(*kind);
                for v in [x, y, z] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            Msg::List { t, servers } => {
                out.push(LIST);
                out.extend_from_slice(&t.to_le_bytes());
                let n = servers.len().min(LIST_CHUNK);
                out.push(n as u8);
                for s in &servers[..n] {
                    out.extend_from_slice(&s.ip);
                    out.extend_from_slice(&s.port.to_le_bytes());
                    put_server_name(&mut out, &s.name);
                    out.push(s.players);
                    out.push(s.max);
                }
            }
        }
        out
    }

    /// The message in a datagram, if it is one of ours, of this version, whole.
    pub fn decode(bytes: &[u8]) -> Option<Msg> {
        let mut r = Reader { bytes, at: 0 };
        if r.take(4)? != MAGIC || r.u8()? != VERSION {
            return None;
        }
        let msg = match r.u8()? {
            HELLO => Msg::Hello { name: r.text()?, game: r.u32()?, key: r.take(16)?.try_into().ok()?, password: r.text()? },
            WELCOME => Msg::Welcome { id: r.u16()?, players: r.u8()? },
            REFUSED => Msg::Refused { reason: r.text()? },
            STATE => Msg::State(r.state()?),
            OTHER => Msg::Other(r.state()?),
            ROSTER => {
                let n = usize::from(r.u8()?);
                if n > MAX_PLAYERS {
                    return None;
                }
                let mut players = Vec::with_capacity(n);
                for _ in 0..n {
                    players.push((r.u16()?, r.text()?));
                }
                Msg::Roster(players)
            }
            BYE => Msg::Bye,
            PING => Msg::Ping(r.u64()?),
            PONG => Msg::Pong(r.u64()?),
            EVENT => Msg::Event(r.event()?),
            RELAY => Msg::Relay(r.event()?),
            INFO_QUERY => Msg::InfoQuery(r.u64()?),
            INFO => Msg::Info { t: r.u64()?, name: r.server_name()?, players: r.u8()?, max: r.u8()?, locked: r.u8()? != 0 },
            ANNOUNCE => Msg::Announce { name: r.server_name()?, port: r.u16()?, players: r.u8()?, max: r.u8()? },
            LIST_QUERY => Msg::ListQuery(r.u64()?),
            LIST => {
                let t = r.u64()?;
                let n = usize::from(r.u8()?);
                if n > LIST_CHUNK {
                    return None;
                }
                let mut servers = Vec::with_capacity(n);
                for _ in 0..n {
                    let ip: [u8; 4] = r.take(4)?.try_into().ok()?;
                    servers.push(Listed { ip, port: r.u16()?, name: r.server_name()?, players: r.u8()?, max: r.u8()? });
                }
                Msg::List { t, servers }
            }
            SEAT_TAKEN => Msg::SeatTaken { by: r.u16()? },
            PINGS => {
                let n = usize::from(r.u8()?);
                if n > MAX_PLAYERS {
                    return None;
                }
                let mut list = Vec::with_capacity(n);
                for _ in 0..n {
                    list.push((r.u16()?, r.u16()?));
                }
                Msg::Pings(list)
            }
            ADMIN => Msg::Admin { kind: r.u8()?, x: r.f32()?, y: r.f32()?, z: r.f32()? },
            WORLD => {
                let from = r.u16()?;
                let n = usize::from(r.u8()?);
                if n > WORLD_CHUNK {
                    return None;
                }
                let mut things = Vec::with_capacity(n);
                for _ in 0..n {
                    things.push(WorldThing {
                        id: r.u16()?,
                        kind: r.u8()?,
                        flags: r.u8()?,
                        health: r.u8()?,
                        model: r.u64()?,
                        driver: r.u64()?,
                        x: r.f32()?,
                        y: r.f32()?,
                        z: r.f32()?,
                        heading: r.f32()?,
                        vx: r.f32()?,
                        vy: r.f32()?,
                        vz: r.f32()?,
                        pitch: r.f32()?,
                        roll: r.f32()?,
                    });
                }
                Msg::World { from, things }
            }
            VOICE => {
                let (from, seq, n) = (r.u16()?, r.u16()?, usize::from(r.u16()?));
                if n > VOICE_MAX {
                    return None;
                }
                Msg::Voice { from, seq, data: r.take(n)?.to_vec() }
            }
            DATA => Msg::Data { from: r.u16()?, scope: r.u8()?, ent: r.u16()?, key: r.bag()?, value: r.bag()? },
            _ => return None,
        };
        // Nothing left over: a datagram is one message.
        (r.at == bytes.len()).then_some(msg)
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let got = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(got)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        let v = f32::from_le_bytes(self.take(4)?.try_into().ok()?);
        v.is_finite().then_some(v)
    }
    fn bag(&mut self) -> Option<String> {
        let n = usize::from(self.u8()?);
        if n > DATA_MAX {
            return None;
        }
        let s = std::str::from_utf8(self.take(n)?).ok()?.to_string();
        s.chars().all(|c| c.is_ascii_graphic() || c == ' ').then_some(s)
    }

    fn text(&mut self) -> Option<String> {
        let n = usize::from(self.u8()?);
        let raw = self.take(n)?;
        let t = std::str::from_utf8(raw).ok()?;
        t.chars().all(|c| c.is_ascii_graphic() || c == ' ').then(|| t.to_string())
    }
    fn server_name(&mut self) -> Option<String> {
        let t = self.text()?;
        (!t.is_empty() && t.len() <= SERVER_NAME_MAX).then_some(t)
    }
    fn state(&mut self) -> Option<State> {
        let start = self.at;
        let s = State {
            id: self.u16()?,
            seq: self.u32()?,
            x: self.f32()?,
            y: self.f32()?,
            z: self.f32()?,
            heading: self.f32()?,
            speed: self.f32()?,
            vx: self.f32()?,
            vy: self.f32()?,
            vz: self.f32()?,
            pitch: self.f32()?,
            roll: self.f32()?,
            yaw: self.f32()?,
            ang_vx: self.f32()?,
            ang_vy: self.f32()?,
            ang_vz: self.f32()?,
            model: self.u64()?,
            vehicle: self.u64()?,
            seat: self.u8()? as i8,
            flags: self.u8()?,
            clock: self.u32()?,
            weather: self.u32()?,
            weapon: self.u32()?,
            aim_x: self.f32()?,
            aim_y: self.f32()?,
            aim_z: self.f32()?,
            shots: self.u16()?,
            body: self.f32()?,
            engine: self.f32()?,
            health: self.u8()?,
            wanted: self.u8()?,
            moves: self.u16()?,
            anim: self.u16()?,
            guards: self.u8()?,
            guard_model: self.u64()?,
            doors: self.u8()?,
            tyres: self.u8()?,
            windows: self.u8()?,
            time_ms: self.u32()?,
            room: self.u32()?,
        };
        debug_assert_eq!(self.at - start, STATE_LEN);
        Some(s)
    }
    fn event(&mut self) -> Option<Event> {
        let from = self.u16()?;
        let n = self.u32()?;
        let what = match self.u8()? {
            WHAT_CHAT => {
                let t = self.text()?;
                (t.len() <= CHAT_MAX).then_some(What::Chat(t))?
            }
            WHAT_SPAWN => What::Spawn {
                kind: self.u8()?,
                model: self.u64()?,
                x: self.f32()?,
                y: self.f32()?,
                z: self.f32()?,
                heading: self.f32()?,
            },
            WHAT_UNSPAWN => What::Unspawn,
            WHAT_HIT => What::Hit { target: self.u16()?, amount: self.u16()? },
            WHAT_PING => What::Ping { kind: self.u8()?, x: self.f32()?, y: self.f32()?, z: self.f32()? },
            WHAT_WORLD_HIT => What::WorldHit { owner: self.u16()?, id: self.u16()?, kind: self.u8()? },
            WHAT_THROW => What::Throw { weapon: self.u32()?, x: self.f32()?, y: self.f32()?, z: self.f32()?, vx: self.f32()?, vy: self.f32()?, vz: self.f32()? },
            WHAT_CUSTOM => What::Custom { kind: self.bag()?, text: self.bag()? },
            _ => return None,
        };
        Some(Event { from, n, what })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> State {
        State {
            id: 3,
            seq: 77,
            x: -1234.5,
            y: 987.25,
            z: 4.0,
            heading: 1.5,
            speed: 6.5,
            vx: 1.0,
            vy: -2.0,
            vz: 0.25,
            pitch: 3.0,
            roll: -4.0,
            yaw: 90.0,
            ang_vx: 0.5,
            ang_vy: -0.25,
            ang_vz: 2.75,
            model: 0x6B13_B6B4_3F95_9856,
            vehicle: 0,
            seat: -2,
            flags: FLAG_AIMING,
            clock: 13 * 3600 + 5 * 60,
            weather: 0x614A_1F91,
            weapon: 0x1B06_D571,
            aim_x: 10.0,
            aim_y: -20.0,
            aim_z: 3.5,
            shots: 65_535,
            body: 812.5,
            engine: 990.0,
            health: 73,
            wanted: 3,
            moves: MOVE_JUMPING | MOVE_WRECKED,
            anim: 1234,
            guards: 2,
            guard_model: 0x0123_4567_89AB_CDEF,
            doors: 0b10_0001,
            tyres: 0b100,
            windows: 0b1100_0000,
            time_ms: 4_000_000_123,
            room: 0x1234_5678,
        }
    }

    #[test]
    fn every_message_goes_and_comes_back_the_same() {
        let all = [
            Msg::Hello { name: "Jamie".into(), game: 1_794_606_036, key: [7; 16], password: "secret pass".into() },
            Msg::Welcome { id: 9, players: 2 },
            Msg::Refused { reason: "The room is full".into() },
            Msg::State(sample()),
            Msg::Other(sample()),
            Msg::Roster(vec![(1, "Ann".into()), (2, "Bo".into())]),
            Msg::Bye,
            Msg::Ping(123_456),
            Msg::Pong(u64::MAX),
            Msg::Event(Event { from: 0, n: 1, what: What::Chat("hello all".into()) }),
            Msg::Relay(Event { from: 4, n: 2, what: What::Chat("x".repeat(CHAT_MAX)) }),
            Msg::Relay(Event {
                from: 4,
                n: 3,
                what: What::Spawn { kind: SPAWN_VEHICLE, model: 0x1234_5678_9ABC_DEF0, x: 1.0, y: 2.0, z: 3.0, heading: 0.5 },
            }),
            Msg::Event(Event { from: 0, n: u32::MAX, what: What::Unspawn }),
            Msg::Event(Event { from: 0, n: 7, what: What::Hit { target: 3, amount: 45 } }),
            Msg::Relay(Event { from: 2, n: 8, what: What::Ping { kind: PING_WAYPOINT, x: 1.5, y: -2.0, z: 30.0 } }),
            Msg::InfoQuery(5),
            Msg::Info { t: 5, name: "Jamie's server".into(), players: 3, max: 32, locked: true },
            Msg::Announce { name: "x".repeat(SERVER_NAME_MAX), port: 7788, players: 0, max: 32 },
            Msg::ListQuery(9),
            Msg::List {
                t: 9,
                servers: (0..LIST_CHUNK as u8)
                    .map(|n| Listed { ip: [10, 0, 0, n], port: 7788, name: "y".repeat(SERVER_NAME_MAX), players: n, max: 32 })
                    .collect(),
            },
            Msg::Roster((0..MAX_PLAYERS as u16).map(|n| (n, "z".repeat(NAME_MAX))).collect()),
            Msg::SeatTaken { by: 31 },
            Msg::Pings((0..MAX_PLAYERS as u16).map(|n| (n, n * 7)).collect()),
            Msg::Admin { kind: ADMIN_TELEPORT, x: 1.5, y: -2.0, z: 30.25 },
            Msg::World {
                from: 7,
                things: (0..WORLD_CHUNK as u16)
                    .map(|n| WorldThing { id: n, kind: WORLD_VEHICLE, flags: WORLD_DRIVEN, health: 90, model: 0xABCD, driver: 0x1234, x: f32::from(n), y: -1.0, z: 2.0, heading: 0.5, vx: 3.0, vy: 0.0, vz: 0.0, pitch: 1.0, roll: -2.0 })
                    .collect(),
            },
            Msg::Relay(Event { from: 2, n: 9, what: What::WorldHit { owner: 3, id: 400, kind: WORLD_KILLED } }),
            Msg::Voice { from: 4, seq: 65535, data: (0..VOICE_MAX).map(|n| n as u8).collect() },
            Msg::Voice { from: 0, seq: 0, data: Vec::new() },
            Msg::Relay(Event { from: 2, n: 10, what: What::Throw { weapon: 0xC24E_18BF, x: 1.0, y: 2.0, z: 3.0, vx: 9.5, vy: -1.0, vz: 4.25 } }),
            Msg::Data { from: 0, scope: DATA_PLAYER, ent: 0, key: "job".into(), value: "police:3".into() },
            Msg::Data { from: 5, scope: DATA_ENTITY, ent: 400, key: "x".repeat(DATA_MAX), value: String::new() },
            Msg::Event(Event { from: 0, n: 11, what: What::Custom { kind: "hud".into(), text: "j".repeat(DATA_MAX) } }),
            Msg::Relay(Event { from: 3, n: 12, what: What::Custom { kind: String::new(), text: String::new() } }),
        ];
        for m in all {
            let bytes = m.encode();
            assert!(bytes.len() <= MAX_DATAGRAM, "{m:?}");
            assert_eq!(Msg::decode(&bytes), Some(m));
        }
    }

    #[test]
    fn foreign_broken_or_other_version_datagrams_are_dropped() {
        let good = Msg::State(sample()).encode();
        assert_eq!(Msg::decode(b"hello"), None);
        assert_eq!(Msg::decode(&good[..good.len() - 1]), None);
        let mut longer = good.clone();
        longer.push(0);
        assert_eq!(Msg::decode(&longer), None);
        let mut other = good.clone();
        other[4] = VERSION + 1;
        assert_eq!(Msg::decode(&other), None);
        let mut nan = good;
        nan[12..16].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(Msg::decode(&nan), None);
    }

    #[test]
    fn chat_is_plain_and_cut_to_its_limit() {
        assert_eq!(clean_chat("  hi there\u{7}  "), "hi there");
        assert_eq!(clean_chat(&"y".repeat(500)).len(), CHAT_MAX);
        let long = Msg::Event(Event { from: 0, n: 1, what: What::Chat("z".repeat(500)) }).encode();
        assert!(long.len() <= MAX_DATAGRAM);
        assert!(matches!(Msg::decode(&long), Some(Msg::Event(Event { what: What::Chat(t), .. })) if t.len() == CHAT_MAX));
    }

    #[test]
    fn server_names_are_plain_short_and_never_empty() {
        assert_eq!(clean_server_name("  Jamie's \u{1}server "), "Jamie's server");
        assert_eq!(clean_server_name("").as_str(), "OdysseyVI server");
        assert_eq!(clean_server_name(&"s".repeat(80)).len(), SERVER_NAME_MAX);
    }

    #[test]
    fn names_are_plain_and_short() {
        assert_eq!(clean("  Jamie\u{0}\n "), "Jamie");
        assert_eq!(clean(&"x".repeat(40)).len(), NAME_MAX);
        assert_eq!(clean("Zoë"), "Zo");
    }
}
