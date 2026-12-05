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
//! How a session goes: the trainer sends [`Msg::Hello`] (room code, name) about once a second until the
//! server answers [`Msg::Welcome`] (its player number) or [`Msg::Refused`]. Then it sends its player's
//! [`State`] 20 times a second; the server passes each one on at once to everyone else in the room
//! ([`Msg::Other`]), and sends the room's [`Msg::Roster`] (numbers and names) every second and whenever
//! someone comes or goes. [`Msg::Ping`] / [`Msg::Pong`] keep the line open and measure the delay. A
//! player the server hasn't heard from for [`TIMEOUT_SECS`] is dropped; [`Msg::Bye`] leaves at once.

/// The first four bytes of every message.
pub const MAGIC: [u8; 4] = *b"OVMP";
/// The protocol's version: a server and trainer of different versions refuse each other. 2 (1.1.3B47):
/// states carry velocity and the vehicle's tilt, so the others' walking and driving can be drawn. 3
/// (1.1.3B49): states carry the game clock and weather, so the room shares one time of day.
pub const VERSION: u8 = 3;
/// The server's port unless set otherwise.
pub const PORT: u16 = 7788;
/// The most players in one room.
pub const ROOM_MAX: usize = 16;
/// The longest name and room code.
pub const NAME_MAX: usize = 24;
/// Seconds without a word before a player is dropped.
pub const TIMEOUT_SECS: u64 = 10;
/// The biggest message: a full roster.
pub const MAX_DATAGRAM: usize = 6 + 1 + ROOM_MAX * (2 + 1 + NAME_MAX);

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
}

/// No clock in a state.
pub const NO_CLOCK: u32 = u32::MAX;

pub const FLAG_DEAD: u8 = 1;
pub const FLAG_AIMING: u8 = 2;
pub const FLAG_SHOOTING: u8 = 4;

const STATE_LEN: usize = 2 + 4 + 4 * 11 + 8 + 8 + 1 + 1 + 4 + 4;

/// One message.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// Trainer -> server: join this room as this name. `game` is the game's build stamp (0: unknown).
    Hello { room: String, name: String, game: u32 },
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
}

const HELLO: u8 = 1;
const WELCOME: u8 = 2;
const REFUSED: u8 = 3;
const STATE: u8 = 4;
const OTHER: u8 = 5;
const ROSTER: u8 = 6;
const BYE: u8 = 7;
const PING: u8 = 8;
const PONG: u8 = 9;

/// A name or room code as it is sent: printable ASCII, trimmed, at most [`NAME_MAX`] bytes.
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(NAME_MAX).collect::<String>().trim().to_string()
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    let t = clean(text);
    out.push(t.len() as u8);
    out.extend_from_slice(t.as_bytes());
}

fn put_state(out: &mut Vec<u8>, s: &State) {
    out.extend_from_slice(&s.id.to_le_bytes());
    out.extend_from_slice(&s.seq.to_le_bytes());
    for v in [s.x, s.y, s.z, s.heading, s.speed, s.vx, s.vy, s.vz, s.pitch, s.roll, s.yaw] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&s.model.to_le_bytes());
    out.extend_from_slice(&s.vehicle.to_le_bytes());
    out.push(s.seat as u8);
    out.push(s.flags);
    out.extend_from_slice(&s.clock.to_le_bytes());
    out.extend_from_slice(&s.weather.to_le_bytes());
}

impl Msg {
    /// The datagram for this message.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(&MAGIC);
        out.push(VERSION);
        match self {
            Msg::Hello { room, name, game } => {
                out.push(HELLO);
                put_text(&mut out, room);
                put_text(&mut out, name);
                out.extend_from_slice(&game.to_le_bytes());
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
                let n = players.len().min(ROOM_MAX);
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
            HELLO => Msg::Hello { room: r.text()?, name: r.text()?, game: r.u32()? },
            WELCOME => Msg::Welcome { id: r.u16()?, players: r.u8()? },
            REFUSED => Msg::Refused { reason: r.text()? },
            STATE => Msg::State(r.state()?),
            OTHER => Msg::Other(r.state()?),
            ROSTER => {
                let n = usize::from(r.u8()?);
                if n > ROOM_MAX {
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
    fn text(&mut self) -> Option<String> {
        let n = usize::from(self.u8()?);
        let raw = self.take(n)?;
        let t = std::str::from_utf8(raw).ok()?;
        t.chars().all(|c| c.is_ascii_graphic() || c == ' ').then(|| t.to_string())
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
            model: self.u64()?,
            vehicle: self.u64()?,
            seat: self.u8()? as i8,
            flags: self.u8()?,
            clock: self.u32()?,
            weather: self.u32()?,
        };
        debug_assert_eq!(self.at - start, STATE_LEN);
        Some(s)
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
            model: 0x6B13_B6B4_3F95_9856,
            vehicle: 0,
            seat: -2,
            flags: FLAG_AIMING,
            clock: 13 * 3600 + 5 * 60,
            weather: 0x614A_1F91,
        }
    }

    #[test]
    fn every_message_goes_and_comes_back_the_same() {
        let all = [
            Msg::Hello { room: "beach-party".into(), name: "Jamie".into(), game: 1_794_606_036 },
            Msg::Welcome { id: 9, players: 2 },
            Msg::Refused { reason: "The room is full".into() },
            Msg::State(sample()),
            Msg::Other(sample()),
            Msg::Roster(vec![(1, "Ann".into()), (2, "Bo".into())]),
            Msg::Bye,
            Msg::Ping(123_456),
            Msg::Pong(u64::MAX),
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
    fn names_are_plain_and_short() {
        assert_eq!(clean("  Jamie\u{0}\n "), "Jamie");
        assert_eq!(clean(&"x".repeat(40)).len(), NAME_MAX);
        assert_eq!(clean("Zoë"), "Zo");
    }
}
