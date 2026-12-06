//! OdzAdmin (OdysseyVI 1.1.3B58): the server's web admin panel.
//!
//! Served by the server itself on TCP port 40120 (`--admin-port`, `--no-admin`), standard library only: a
//! small HTTP server, the panel's page (`admin.html`, built in) and a JSON API behind a login. The first
//! time, the server's window shows a PIN; whoever opens the panel with it makes the first admin account.
//!
//! What it keeps, in the `odzadmin` folder beside the server: admin accounts (`admins.txt`, passwords as
//! salted PBKDF2-SHA256), bans (`bans.txt`), the whitelist (`whitelist.txt`), settings (`settings.txt`) and
//! what admins did (`history.txt`).

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::Server;
use super::proto::MAX_PLAYERS;

/// The panel's default port (the one txAdmin users know).
pub const PORT: u16 = 40120;

/// Seconds since 1970.
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// ---------------------------------------------------------------------------------------------------------
// Bytes through the game port and the server's lines, for the dashboard and the console.

pub static BYTES_IN: AtomicU64 = AtomicU64::new(0);
pub static BYTES_OUT: AtomicU64 = AtomicU64::new(0);

/// The server's last lines, numbered (for the live console).
static LINES: Mutex<(u64, VecDeque<(u64, String)>)> = Mutex::new((0, VecDeque::new()));
const LINES_KEPT: usize = 2000;

pub fn keep_line(line: &str) {
    let mut l = LINES.lock().unwrap_or_else(|e| e.into_inner());
    l.0 += 1;
    let n = l.0;
    l.1.push_back((n, line.to_string()));
    while l.1.len() > LINES_KEPT {
        l.1.pop_front();
    }
}

fn lines_after(after: u64) -> (u64, Vec<(u64, String)>) {
    let l = LINES.lock().unwrap_or_else(|e| e.into_inner());
    (l.0, l.1.iter().filter(|(n, _)| *n > after).cloned().collect())
}

// ---------------------------------------------------------------------------------------------------------
// SHA-256, HMAC and PBKDF2 (for passwords), and random tokens.

pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
        0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
        0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
        0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
        0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
        0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&sha256(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(data);
    let mut outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&sha256(&inner));
    sha256(&outer)
}

/// PBKDF2-HMAC-SHA256, one block.
pub fn pbkdf2(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut first = salt.to_vec();
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac(password, &first);
    let mut out = u;
    for _ in 1..rounds {
        u = hmac(password, &u);
        for (o, x) in out.iter_mut().zip(u.iter()) {
            *o ^= x;
        }
    }
    out
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

/// 32 random bytes: the system's random hasher keys, the time and a count, mixed.
pub fn random() -> [u8; 32] {
    use std::hash::{BuildHasher, RandomState};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut seed = Vec::with_capacity(48);
    for k in 0..4u64 {
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        seed.extend_from_slice(&RandomState::new().hash_one((k, n, t)).to_le_bytes());
    }
    sha256(&seed)
}

const ROUNDS: u32 = 20_000;

fn hash_password(password: &str, salt: &[u8]) -> [u8; 32] {
    pbkdf2(password.as_bytes(), salt, ROUNDS)
}

/// Compares without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ---------------------------------------------------------------------------------------------------------
// A little JSON: written by hand, and read into values.

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            // Never a closing script tag inside a page.
            '<' => out.push_str("\\u003c"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn get(&self, key: &str) -> &J {
        match self {
            J::Obj(all) => all.iter().find(|(k, _)| k == key).map_or(&J::Null, |(_, v)| v),
            _ => &J::Null,
        }
    }
    pub fn str(&self) -> String {
        match self {
            J::Str(s) => s.clone(),
            J::Num(n) => n.to_string(),
            _ => String::new(),
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            J::Num(n) => Some(*n),
            J::Str(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
}

pub fn parse(text: &str) -> Option<J> {
    let mut p = Parser { b: text.as_bytes(), at: 0, depth: 0 };
    let v = p.value()?;
    p.ws();
    (p.at == p.b.len()).then_some(v)
}

struct Parser<'a> {
    b: &'a [u8],
    at: usize,
    depth: u32,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.at < self.b.len() && matches!(self.b[self.at], b' ' | b'\n' | b'\r' | b'\t') {
            self.at += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        self.ws();
        (self.b.get(self.at) == Some(&c)).then(|| self.at += 1)
    }
    fn value(&mut self) -> Option<J> {
        self.ws();
        self.depth += 1;
        if self.depth > 16 {
            return None;
        }
        let v = match *self.b.get(self.at)? {
            b'{' => {
                self.at += 1;
                let mut all = Vec::new();
                if self.eat(b'}').is_none() {
                    loop {
                        self.ws();
                        let J::Str(k) = self.string()? else { return None };
                        self.eat(b':')?;
                        all.push((k, self.value()?));
                        if self.eat(b',').is_none() {
                            self.eat(b'}')?;
                            break;
                        }
                    }
                }
                J::Obj(all)
            }
            b'[' => {
                self.at += 1;
                let mut all = Vec::new();
                if self.eat(b']').is_none() {
                    loop {
                        all.push(self.value()?);
                        if self.eat(b',').is_none() {
                            self.eat(b']')?;
                            break;
                        }
                    }
                }
                J::Arr(all)
            }
            b'"' => self.string()?,
            b't' => self.word("true", J::Bool(true))?,
            b'f' => self.word("false", J::Bool(false))?,
            b'n' => self.word("null", J::Null)?,
            _ => {
                let start = self.at;
                while self.at < self.b.len() && matches!(self.b[self.at], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.at += 1;
                }
                J::Num(std::str::from_utf8(&self.b[start..self.at]).ok()?.parse().ok()?)
            }
        };
        self.depth -= 1;
        Some(v)
    }
    fn word(&mut self, w: &str, v: J) -> Option<J> {
        self.b[self.at..].starts_with(w.as_bytes()).then(|| {
            self.at += w.len();
            v
        })
    }
    fn string(&mut self) -> Option<J> {
        if self.b.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.b.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.at)?;
                    self.at += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'b' | b'f' => {}
                        b'u' => {
                            let code = u32::from_str_radix(std::str::from_utf8(self.b.get(self.at..self.at + 4)?).ok()?, 16).ok()?;
                            self.at += 4;
                            let ch = char::from_u32(code).unwrap_or('?');
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        other => out.push(other),
                    }
                }
                c => out.push(c),
            }
        }
        Some(J::Str(String::from_utf8(out).ok()?))
    }
}

// ---------------------------------------------------------------------------------------------------------
// What the panel keeps.

/// One ban: by name and by address (either matches), until when (0: for ever).
#[derive(Clone, Debug, PartialEq)]
pub struct Ban {
    pub id: u32,
    pub name: String,
    pub ip: String,
    /// 1.1.3B59: the player's lasting ID ("license:..."), empty when not known.
    pub license: String,
    pub reason: String,
    pub by: String,
    pub when: u64,
    pub until: u64,
}

impl Ban {
    pub fn active(&self, now: u64) -> bool {
        self.until == 0 || now < self.until
    }
    pub fn matches(&self, name: &str, ip: &str, license: &str) -> bool {
        (!self.name.is_empty() && self.name.eq_ignore_ascii_case(name))
            || (!self.ip.is_empty() && self.ip == ip)
            || (!self.license.is_empty() && self.license == license)
    }
}

/// The panel's settings (kept in `settings.txt`).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Shown to each player as they join (empty: nothing).
    pub motd: String,
    pub whitelist_on: bool,
    pub whitelist: Vec<String>,
    /// The most players let in (up to 32).
    pub max_players: usize,
    /// 1.1.3B59: the password players need (empty: none).
    pub password: String,
    /// 1.1.3B59: when the server restarts each day (hour, minute, UTC), with warnings beforehand.
    pub restarts: Vec<(u8, u8)>,
    /// 1.1.3B59: messages said to everyone in turn, one every `message_every` minutes (0: never).
    pub messages: Vec<String>,
    pub message_every: u32,
    /// 1.1.3B59: trainer god mode and invisibility not allowed (warned, then kicked after 30 s).
    pub no_god: bool,
    pub no_invisible: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            motd: String::new(),
            whitelist_on: false,
            whitelist: Vec::new(),
            max_players: MAX_PLAYERS,
            password: String::new(),
            restarts: Vec::new(),
            messages: Vec::new(),
            message_every: 0,
            no_god: false,
            no_invisible: false,
        }
    }
}

/// "06:00, 18:30" as times of day (bad ones left out, at most 12, in order).
pub fn parse_times(text: &str) -> Vec<(u8, u8)> {
    let mut all: Vec<(u8, u8)> = text
        .split([',', ' ', ';'])
        .filter_map(|t| {
            let (h, m) = t.trim().split_once(':')?;
            let (h, m) = (h.trim().parse::<u8>().ok()?, m.trim().parse::<u8>().ok()?);
            (h < 24 && m < 60).then_some((h, m))
        })
        .collect();
    all.sort_unstable();
    all.dedup();
    all.truncate(12);
    all
}

pub fn times_text(times: &[(u8, u8)]) -> String {
    times.iter().map(|(h, m)| format!("{h:02}:{m:02}")).collect::<Vec<_>>().join(", ")
}

/// 1.1.3B59: a player the server has seen: their lasting ID, last name, first and last time here, time played,
/// times joined, and admins' notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub license: String,
    pub name: String,
    pub first: u64,
    pub last: u64,
    pub played: u64,
    pub joins: u32,
    pub notes: String,
}

pub fn load_known(dir: &Option<PathBuf>) -> HashMap<String, Known> {
    read_lines(dir, "players.txt")
        .iter()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 7).then(|| Known {
                license: f[0].into(),
                name: f[1].into(),
                first: f[2].parse().unwrap_or(0),
                last: f[3].parse().unwrap_or(0),
                played: f[4].parse().unwrap_or(0),
                joins: f[5].parse().unwrap_or(0),
                notes: f[6].replace("\\n", "\n"),
            })
        })
        .map(|k| (k.license.clone(), k))
        .collect()
}

pub fn save_known(dir: &Option<PathBuf>, all: &HashMap<String, Known>) {
    let mut list: Vec<&Known> = all.values().collect();
    list.sort_by(|a, b| b.last.cmp(&a.last));
    let text: String = list
        .iter()
        .map(|k| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                field(&k.license),
                field(&k.name),
                k.first,
                k.last,
                k.played,
                k.joins,
                field(&k.notes.replace('\n', "\\n"))
            )
        })
        .collect();
    write_file(dir, "players.txt", &text);
}

/// One thing an admin did.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub when: u64,
    pub admin: String,
    pub what: String,
    pub target: String,
    pub reason: String,
}

/// Tabs and line ends out of a field kept in a file.
fn field(s: &str) -> String {
    s.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect()
}

fn read_lines(dir: &Option<PathBuf>, file: &str) -> Vec<String> {
    dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(file)).ok()).unwrap_or_default().lines().map(str::to_string).collect()
}

fn write_file(dir: &Option<PathBuf>, file: &str, text: &str) {
    if let Some(d) = dir {
        let _ = std::fs::create_dir_all(d);
        let tmp = d.join(format!("{file}.new"));
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, d.join(file));
        }
    }
}

pub fn load_bans(dir: &Option<PathBuf>) -> Vec<Ban> {
    read_lines(dir, "bans.txt")
        .iter()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 7).then(|| Ban {
                id: f[0].parse().unwrap_or(0),
                name: f[1].into(),
                ip: f[2].into(),
                license: f.get(7).map(|l| l.to_string()).unwrap_or_default(),
                reason: f[3].into(),
                by: f[4].into(),
                when: f[5].parse().unwrap_or(0),
                until: f[6].parse().unwrap_or(0),
            })
        })
        .collect()
}

pub fn save_bans(dir: &Option<PathBuf>, bans: &[Ban]) {
    let text: String = bans
        .iter()
        .map(|b| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", b.id, field(&b.name), field(&b.ip), field(&b.reason), field(&b.by), b.when, b.until, field(&b.license)))
        .collect();
    write_file(dir, "bans.txt", &text);
}

pub fn load_settings(dir: &Option<PathBuf>) -> Settings {
    let mut s = Settings::default();
    for l in read_lines(dir, "settings.txt") {
        if let Some((k, v)) = l.split_once('=') {
            match k.trim() {
                "motd" => s.motd = v.trim().to_string(),
                "whitelist" => s.whitelist_on = v.trim() == "on",
                "max_players" => s.max_players = v.trim().parse().unwrap_or(MAX_PLAYERS).clamp(1, MAX_PLAYERS),
                "password" => s.password = v.trim().to_string(),
                "restarts" => s.restarts = parse_times(v),
                "message_every" => s.message_every = v.trim().parse().unwrap_or(0).min(1440),
                "no_god" => s.no_god = v.trim() == "on",
                "no_invisible" => s.no_invisible = v.trim() == "on",
                _ => {}
            }
        }
    }
    s.whitelist = read_lines(dir, "whitelist.txt").into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    s.messages = read_lines(dir, "messages.txt").into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).take(50).collect();
    s
}

pub fn save_settings(dir: &Option<PathBuf>, s: &Settings) {
    write_file(
        dir,
        "settings.txt",
        &format!(
            "motd={}\nwhitelist={}\nmax_players={}\npassword={}\nrestarts={}\nmessage_every={}\nno_god={}\nno_invisible={}\n",
            field(&s.motd),
            if s.whitelist_on { "on" } else { "off" },
            s.max_players,
            field(&s.password),
            times_text(&s.restarts),
            s.message_every,
            if s.no_god { "on" } else { "off" },
            if s.no_invisible { "on" } else { "off" }
        ),
    );
    write_file(dir, "messages.txt", &s.messages.iter().map(|m| format!("{}\n", field(m))).collect::<String>());
    write_file(dir, "whitelist.txt", &s.whitelist.iter().map(|n| format!("{}\n", field(n))).collect::<String>());
}

pub fn load_history(dir: &Option<PathBuf>) -> VecDeque<Action> {
    let mut all: VecDeque<Action> = read_lines(dir, "history.txt")
        .iter()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 5).then(|| Action { when: f[0].parse().unwrap_or(0), admin: f[1].into(), what: f[2].into(), target: f[3].into(), reason: f[4].into() })
        })
        .collect();
    while all.len() > HISTORY_KEPT {
        all.pop_front();
    }
    all
}

const HISTORY_KEPT: usize = 1000;

pub fn add_history(dir: &Option<PathBuf>, all: &mut VecDeque<Action>, a: Action) {
    if let Some(d) = dir {
        let _ = std::fs::create_dir_all(d);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("history.txt")) {
            let _ = writeln!(f, "{}\t{}\t{}\t{}\t{}", a.when, field(&a.admin), field(&a.what), field(&a.target), field(&a.reason));
        }
    }
    all.push_back(a);
    while all.len() > HISTORY_KEPT {
        all.pop_front();
    }
}

// ---------------------------------------------------------------------------------------------------------
// Admins and logins.

struct Admin {
    user: String,
    salt: Vec<u8>,
    hash: Vec<u8>,
}

struct Panel {
    dir: Option<PathBuf>,
    admins: Vec<Admin>,
    /// The PIN that makes the first admin (while there's none).
    pin: String,
    /// Logged in: token -> (user, until).
    sessions: HashMap<String, (String, Instant)>,
    /// Failed logins by address: (count, since).
    failures: HashMap<IpAddr, (u32, Instant)>,
}

const SESSION: Duration = Duration::from_secs(12 * 3600);

impl Panel {
    fn load(dir: Option<PathBuf>) -> Panel {
        let admins = read_lines(&dir, "admins.txt")
            .iter()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                (f.len() >= 3).then(|| Some(Admin { user: f[0].into(), salt: unhex(f[1])?, hash: unhex(f[2])? })).flatten()
            })
            .collect();
        let r = random();
        let pin = format!("{:04}", u16::from_le_bytes([r[0], r[1]]) % 10_000);
        Panel { dir, admins, pin, sessions: HashMap::new(), failures: HashMap::new() }
    }
    fn save(&self) {
        write_file(&self.dir, "admins.txt", &self.admins.iter().map(|a| format!("{}\t{}\t{}\n", field(&a.user), hex(&a.salt), hex(&a.hash))).collect::<String>());
    }
    fn set_password(&mut self, user: &str, password: &str) {
        let salt = random()[..16].to_vec();
        let hash = hash_password(password, &salt).to_vec();
        match self.admins.iter_mut().find(|a| a.user.eq_ignore_ascii_case(user)) {
            Some(a) => {
                a.salt = salt;
                a.hash = hash;
            }
            None => self.admins.push(Admin { user: user.to_string(), salt, hash }),
        }
        self.save();
    }
    fn check(&self, user: &str, password: &str) -> Option<String> {
        let a = self.admins.iter().find(|a| a.user.eq_ignore_ascii_case(user))?;
        same(&hash_password(password, &a.salt), &a.hash).then(|| a.user.clone())
    }
    fn login(&mut self, user: String) -> String {
        let token = hex(&random());
        let now = Instant::now();
        self.sessions.retain(|_, (_, until)| *until > now);
        self.sessions.insert(token.clone(), (user, now + SESSION));
        token
    }
    fn who(&self, token: &str) -> Option<String> {
        self.sessions.get(token).filter(|(_, until)| *until > Instant::now()).map(|(u, _)| u.clone())
    }
    /// Too many wrong logins from an address: 8 a quarter of an hour.
    fn blocked(&mut self, ip: IpAddr) -> bool {
        let now = Instant::now();
        self.failures.retain(|_, (_, since)| now.duration_since(*since) < Duration::from_secs(900));
        self.failures.get(&ip).is_some_and(|(n, _)| *n >= 8)
    }
    fn failed(&mut self, ip: IpAddr) {
        let e = self.failures.entry(ip).or_insert((0, Instant::now()));
        e.0 += 1;
    }
}

/// A name an admin may have: letters, digits, `_ - .`, 3-24 long.
pub fn good_user(name: &str) -> bool {
    (3..=24).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

// ---------------------------------------------------------------------------------------------------------
// The web server.

/// Everything a request can reach.
pub struct Ctx {
    pub server: Arc<Mutex<Server>>,
    pub socket: Arc<UdpSocket>,
    pub port: u16,
    pub started: Instant,
    panel: Mutex<Panel>,
}

/// Starts the panel on `bind:port` (a thread); says where and, with no admin yet, the PIN.
pub fn start(bind: &str, port: u16, server: Arc<Mutex<Server>>, socket: Arc<UdpSocket>, game_port: u16, dir: Option<PathBuf>) {
    let listener = match TcpListener::bind((bind, port)) {
        Ok(l) => l,
        Err(e) => {
            super::say(&format!("OdzAdmin couldn't listen on {bind}:{port} (TCP): {e}. The game server runs on without it."));
            return;
        }
    };
    let panel = Panel::load(dir);
    if panel.admins.is_empty() {
        // 1.1.3B59: the PIN on lines of its own, so it can't be missed.
        super::say("==================================================================");
        super::say(&format!("  OdzAdmin PIN:  {}", panel.pin));
        super::say(&format!("  Open http://localhost:{port} (or http://this-server's-address:{port}),"));
        super::say("  type the PIN and make your admin account.");
        super::say("==================================================================");
    } else {
        super::say(&format!("OdzAdmin: the admin panel is on http://<this machine's address>:{port} ({} admin accounts)", panel.admins.len()));
    }
    let ctx = Arc::new(Ctx { server, socket, port: game_port, started: Instant::now(), panel: Mutex::new(panel) });
    std::thread::spawn(move || {
        static OPEN: AtomicUsize = AtomicUsize::new(0);
        for stream in listener.incoming().flatten() {
            if OPEN.load(Ordering::Relaxed) >= 32 {
                continue;
            }
            OPEN.fetch_add(1, Ordering::Relaxed);
            let ctx = Arc::clone(&ctx);
            std::thread::spawn(move || {
                serve(stream, &ctx);
                OPEN.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
}

/// One request read in.
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub cookie: Option<String>,
    pub csrf: bool,
    pub body: String,
    pub ip: IpAddr,
}

pub struct Response {
    pub status: &'static str,
    pub kind: &'static str,
    pub body: String,
    pub cookie: Option<String>,
}

fn json(status: &'static str, body: String) -> Response {
    Response { status, kind: "application/json", body, cookie: None }
}

fn ok() -> Response {
    json("200 OK", "{\"ok\":true}".into())
}

fn fail(status: &'static str, why: &str) -> Response {
    json(status, format!("{{\"ok\":false,\"error\":{}}}", esc(why)))
}

fn read_request(stream: &mut TcpStream, ip: IpAddr) -> Option<Request> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let head_end = loop {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(p) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break p;
        }
        if data.len() > 16 * 1024 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&data[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?.to_string();
    let (path, query) = target.split_once('?').map_or((target.clone(), String::new()), |(p, q)| (p.to_string(), q.to_string()));
    let mut length = 0usize;
    let mut cookie = None;
    let mut csrf = false;
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        match k.as_str() {
            "content-length" => length = v.parse().ok()?,
            "cookie" => cookie = v.split(';').find_map(|c| c.trim().strip_prefix("odz=").map(str::to_string)),
            "x-odz" => csrf = v == "1",
            _ => {}
        }
    }
    if length > 64 * 1024 {
        return None;
    }
    let mut body = data[head_end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&buf[..n]);
    }
    body.truncate(length);
    Some(Request { method, path, query, cookie, csrf, body: String::from_utf8_lossy(&body).to_string(), ip })
}

fn serve(mut stream: TcpStream, ctx: &Ctx) {
    let ip = stream.peer_addr().map_or(IpAddr::from([0, 0, 0, 0]), |a| a.ip());
    let Some(req) = read_request(&mut stream, ip) else { return };
    let r = route(&req, ctx);
    let mut head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n",
        r.status,
        r.kind,
        r.body.len()
    );
    if let Some(c) = &r.cookie {
        head.push_str(&format!("Set-Cookie: {c}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(r.body.as_bytes());
    let _ = stream.flush();
}

const PAGE: &str = include_str!("admin.html");

fn query_num(q: &str, key: &str) -> Option<u64> {
    q.split('&').find_map(|kv| kv.strip_prefix(key).and_then(|v| v.strip_prefix('=')).and_then(|v| v.parse().ok()))
}

/// What a request gets.
pub fn route(req: &Request, ctx: &Ctx) -> Response {
    if req.method == "GET" && (req.path == "/" || req.path == "/index.html") {
        return Response { status: "200 OK", kind: "text/html", body: PAGE.to_string(), cookie: None };
    }
    if !req.path.starts_with("/api/") {
        return Response { status: "404 Not Found", kind: "text/plain", body: "Not found".into(), cookie: None };
    }
    // Changes only from the panel's own page (a header another site's form can't send).
    if req.method == "POST" && !req.csrf {
        return fail("403 Forbidden", "Refused");
    }
    let body = if req.method == "POST" { parse(if req.body.trim().is_empty() { "{}" } else { &req.body }).unwrap_or(J::Null) } else { J::Null };
    let user = {
        let p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
        req.cookie.as_deref().and_then(|t| p.who(t))
    };
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/status") => {
            let p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
            let name = ctx.server.lock().unwrap_or_else(|e| e.into_inner()).name.clone();
            json(
                "200 OK",
                format!(
                    "{{\"setup\":{},\"user\":{},\"server\":{}}}",
                    p.admins.is_empty(),
                    user.as_deref().map_or("null".into(), esc),
                    esc(&name)
                ),
            )
        }
        ("POST", "/api/setup") => {
            let mut p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
            if !p.admins.is_empty() {
                return fail("409 Conflict", "There's already an admin: log in");
            }
            if p.blocked(req.ip) {
                return fail("429 Too Many Requests", "Too many tries: wait a quarter of an hour");
            }
            if body.get("pin").str().trim() != p.pin {
                p.failed(req.ip);
                return fail("403 Forbidden", "That isn't the PIN the server's window shows");
            }
            let (u, pw) = (body.get("user").str(), body.get("pass").str());
            if !good_user(&u) {
                return fail("400 Bad Request", "A username is 3-24 letters, digits, _ - or .");
            }
            if pw.chars().count() < 8 {
                return fail("400 Bad Request", "A password needs at least 8 characters");
            }
            p.set_password(&u, &pw);
            let token = p.login(u.clone());
            drop(p);
            history(ctx, &u, "Made the first admin", &u, "");
            let mut r = ok();
            r.cookie = Some(format!("odz={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}", SESSION.as_secs()));
            r
        }
        ("POST", "/api/login") => {
            let mut p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
            if p.blocked(req.ip) {
                return fail("429 Too Many Requests", "Too many wrong tries: wait a quarter of an hour");
            }
            match p.check(&body.get("user").str(), &body.get("pass").str()) {
                Some(u) => {
                    let token = p.login(u);
                    let mut r = ok();
                    r.cookie = Some(format!("odz={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}", SESSION.as_secs()));
                    r
                }
                None => {
                    p.failed(req.ip);
                    fail("403 Forbidden", "Wrong username or password")
                }
            }
        }
        ("POST", "/api/logout") => {
            if let Some(t) = &req.cookie {
                ctx.panel.lock().unwrap_or_else(|e| e.into_inner()).sessions.remove(t);
            }
            let mut r = ok();
            r.cookie = Some("odz=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0".into());
            r
        }
        _ => match user {
            None => fail("401 Unauthorized", "Log in first"),
            Some(user) => signed_in(req, &body, &user, ctx),
        },
    }
}

/// Writes down what an admin did (and says it in the server's window).
fn history(ctx: &Ctx, admin: &str, what: &str, target: &str, reason: &str) {
    let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
    let dir = s.data_dir.clone();
    add_history(&dir, &mut s.history, Action { when: unix_now(), admin: admin.into(), what: what.into(), target: target.into(), reason: reason.into() });
    drop(s);
    super::say(&format!("OdzAdmin: {admin}: {what} {target}{}", if reason.is_empty() { String::new() } else { format!(" ({reason})") }));
}

fn send(ctx: &Ctx, out: Vec<(SocketAddr, super::proto::Msg)>) {
    for (to, m) in out {
        let bytes = m.encode();
        BYTES_OUT.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        let _ = ctx.socket.send_to(&bytes, to);
    }
}

fn text_of(j: &J, max: usize) -> String {
    j.str().chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

fn signed_in(req: &Request, body: &J, user: &str, ctx: &Ctx) -> Response {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/state") => json("200 OK", ctx.server.lock().unwrap_or_else(|e| e.into_inner()).panel_json(ctx.started, ctx.port)),
        ("GET", "/api/log") => {
            let (last, lines) = lines_after(query_num(&req.query, "after").unwrap_or(0));
            let items: Vec<String> = lines.iter().map(|(n, t)| format!("[{n},{}]", esc(t))).collect();
            json("200 OK", format!("{{\"last\":{last},\"lines\":[{}]}}", items.join(",")))
        }
        ("POST", "/api/announce") => {
            let text = text_of(body.get("text"), 110);
            if text.is_empty() {
                return fail("400 Bad Request", "Write something to announce");
            }
            let out = ctx.server.lock().unwrap_or_else(|e| e.into_inner()).server_chat(None, &text);
            send(ctx, out);
            history(ctx, user, "Announced", "everyone", &text);
            ok()
        }
        ("POST", "/api/player") => {
            let Some(id) = body.get("id").num().map(|n| n as u16) else { return fail("400 Bad Request", "Which player?") };
            let action = body.get("action").str();
            let text = text_of(body.get("text"), 100);
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            let Some((addr, name, license)) = s.players.iter().find(|(_, p)| p.id == id).map(|(a, p)| (*a, p.name.clone(), p.license.clone())) else {
                return fail("404 Not Found", "That player isn't on the server any more");
            };
            // 1.1.3B59: an admin command for the player, three times (a datagram can be lost; each is harmless twice).
            let order = |kind: u8, at: [f32; 3]| -> Vec<(SocketAddr, super::proto::Msg)> {
                (0..3).map(|_| (addr, super::proto::Msg::Admin { kind, x: at[0], y: at[1], z: at[2] })).collect()
            };
            let (out, what) = match action.as_str() {
                // Moved to another player (by number) or to a spot.
                "teleport" => {
                    let to = match body.get("to").num() {
                        Some(other) => match s.players.values().find(|p| p.id == other as u16).and_then(|p| p.at) {
                            Some(at) => [at[0] + 1.5, at[1], at[2] + 0.5],
                            None => return fail("404 Not Found", "That other player isn't here, or hasn't moved yet"),
                        },
                        None => match (body.get("x").num(), body.get("y").num(), body.get("z").num()) {
                            (Some(x), Some(y), Some(z)) if x.abs() < 1e5 && y.abs() < 1e5 && z.abs() < 1e4 => [x as f32, y as f32, z as f32],
                            _ => return fail("400 Bad Request", "Where to? Pick a player or give X, Y and Z"),
                        },
                    };
                    (order(super::proto::ADMIN_TELEPORT, to), "Teleported")
                }
                "freeze" => (order(super::proto::ADMIN_FREEZE, [0.0; 3]), "Froze"),
                "unfreeze" => (order(super::proto::ADMIN_UNFREEZE, [0.0; 3]), "Unfroze"),
                "heal" => (order(super::proto::ADMIN_HEAL, [0.0; 3]), "Healed"),
                "dm" if !text.is_empty() => (s.server_chat(Some(addr), &format!("(admin to you) {text}")), "Messaged"),
                "warn" if !text.is_empty() => (s.server_chat(Some(addr), &format!("WARNING: {text}")), "Warned"),
                "kick" => (s.kick(addr, &format!("Kicked: {}", if text.is_empty() { "no reason given" } else { &text })), "Kicked"),
                "ban" => {
                    let hours = body.get("hours").num().unwrap_or(0.0).clamp(0.0, 24.0 * 3650.0);
                    let until = if hours <= 0.0 { 0 } else { unix_now() + (hours * 3600.0) as u64 };
                    let reason = if text.is_empty() { "no reason given".to_string() } else { text.clone() };
                    // By name, and by address unless they play on the server's own machine (which would ban the host).
                    let ip = if addr.ip().is_loopback() { String::new() } else { addr.ip().to_string() };
                    s.add_ban(&name, &ip, &license, &reason, user, until);
                    (s.kick(addr, &super::ban_text(&reason, until)), "Banned")
                }
                "dm" | "warn" => return fail("400 Bad Request", "Write the message"),
                _ => return fail("400 Bad Request", "Not an action"),
            };
            drop(s);
            send(ctx, out);
            let reason = if what == "Banned" { format!("{text} ({})", ban_length(body.get("hours").num().unwrap_or(0.0))) } else { text };
            let who = if license.is_empty() { format!("{name} (#{id})") } else { format!("{name} (#{id}, {license})") };
            history(ctx, user, what, &who, &reason);
            ok()
        }
        // 1.1.3B59: restart in so many minutes (0: at once), counted down in the game's chat.
        ("POST", "/api/restart") => {
            let minutes = body.get("minutes").num().unwrap_or(0.0).clamp(0.0, 120.0) as u64;
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            s.restart_at = Some(unix_now() + minutes * 60);
            s.warned.clear();
            drop(s);
            history(ctx, user, "Restarted the server", &if minutes == 0 { "now".to_string() } else { format!("in {minutes} minutes") }, "");
            ok()
        }
        ("POST", "/api/restart_cancel") => {
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            let had = s.restart_at.take().is_some();
            drop(s);
            if !had {
                return fail("409 Conflict", "No restart is coming");
            }
            let out = ctx.server.lock().unwrap_or_else(|e| e.into_inner()).server_chat(None, "The restart is off");
            send(ctx, out);
            history(ctx, user, "Called off the restart", "", "");
            ok()
        }
        ("GET", "/api/alerts") => json("200 OK", ctx.server.lock().unwrap_or_else(|e| e.into_inner()).alerts_json()),
        ("GET", "/api/known") => json("200 OK", ctx.server.lock().unwrap_or_else(|e| e.into_inner()).known_json()),
        ("POST", "/api/notes") => {
            let license = body.get("license").str();
            let notes: String = body.get("notes").str().chars().filter(|c| *c == '\n' || !c.is_control()).take(2000).collect();
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            let Some(k) = s.known.get_mut(&license) else { return fail("404 Not Found", "No such player") };
            k.notes = notes;
            let name = k.name.clone();
            let dir = s.data_dir.clone();
            save_known(&dir, &s.known);
            drop(s);
            history(ctx, user, "Wrote notes on", &format!("{name} ({license})"), "");
            ok()
        }
        ("POST", "/api/kick_all") => {
            let text = text_of(body.get("text"), 100);
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            let all: Vec<SocketAddr> = s.players.keys().copied().collect();
            let mut out = Vec::new();
            for a in all {
                out.extend(s.kick(a, &format!("Kicked: {}", if text.is_empty() { "everyone was kicked" } else { &text })));
            }
            drop(s);
            send(ctx, out);
            history(ctx, user, "Kicked everyone", "", &text);
            ok()
        }
        ("GET", "/api/bans") => json("200 OK", ctx.server.lock().unwrap_or_else(|e| e.into_inner()).bans_json()),
        ("POST", "/api/ban_add") => {
            let (name, ip, license) = (text_of(body.get("name"), 24), text_of(body.get("ip"), 45), text_of(body.get("license"), 40));
            if name.is_empty() && ip.is_empty() && license.is_empty() {
                return fail("400 Bad Request", "Give a name, an address or a license");
            }
            if !license.is_empty() && !license.starts_with("license:") {
                return fail("400 Bad Request", "A license looks like license:0123abcd... (from the player list)");
            }
            if !ip.is_empty() && ip.parse::<IpAddr>().is_err() {
                return fail("400 Bad Request", "That isn't an IP address");
            }
            let hours = body.get("hours").num().unwrap_or(0.0).clamp(0.0, 24.0 * 3650.0);
            let until = if hours <= 0.0 { 0 } else { unix_now() + (hours * 3600.0) as u64 };
            let reason = text_of(body.get("reason"), 100);
            let reason = if reason.is_empty() { "no reason given".to_string() } else { reason };
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            s.add_ban(&name, &ip, &license, &reason, user, until);
            // Anyone on now who matches goes.
            let on: Vec<SocketAddr> =
                s.players.iter().filter(|(a, p)| s.bans.last().is_some_and(|b| b.matches(&p.name, &a.ip().to_string(), &p.license))).map(|(a, _)| *a).collect();
            let mut out = Vec::new();
            for a in on {
                out.extend(s.kick(a, &super::ban_text(&reason, until)));
            }
            drop(s);
            send(ctx, out);
            history(ctx, user, "Banned", &[name, ip, license].iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" / "), &format!("{reason} ({})", ban_length(hours)));
            ok()
        }
        ("POST", "/api/unban") => {
            let id = body.get("id").num().unwrap_or(-1.0) as i64;
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            let Some(at) = s.bans.iter().position(|b| i64::from(b.id) == id) else { return fail("404 Not Found", "No such ban") };
            let b = s.bans.remove(at);
            let dir = s.data_dir.clone();
            save_bans(&dir, &s.bans);
            drop(s);
            history(ctx, user, "Lifted the ban on", &[b.name, b.ip, b.license].iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" / "), "");
            ok()
        }
        ("GET", "/api/settings") => json("200 OK", ctx.server.lock().unwrap_or_else(|e| e.into_inner()).settings_json()),
        ("POST", "/api/settings") => {
            let mut s = ctx.server.lock().unwrap_or_else(|e| e.into_inner());
            let mut changed = Vec::new();
            // Only when a name was given (an empty one would become the default name).
            let given = body.get("name").str();
            let name = if given.trim().is_empty() { String::new() } else { super::proto::clean_server_name(&given) };
            if !name.is_empty() && name != s.name {
                s.name = name.clone();
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::fs::write(exe.with_file_name("server-name.txt"), format!("{name}\n"));
                }
                changed.push(format!("name \"{name}\""));
            }
            if let J::Str(m) = body.get("motd") {
                let m: String = m.chars().filter(|c| !c.is_control()).take(110).collect();
                if m != s.settings.motd {
                    s.settings.motd = m.trim().to_string();
                    changed.push("message of the day".into());
                }
            }
            if let Some(n) = body.get("max_players").num() {
                let n = (n as usize).clamp(1, MAX_PLAYERS);
                if n != s.settings.max_players {
                    s.settings.max_players = n;
                    changed.push(format!("{n} players at most"));
                }
            }
            if let J::Bool(p) = body.get("private") {
                if *p != s.private {
                    s.private = *p;
                    changed.push(if *p { "off the server list".into() } else { "on the server list".to_string() });
                }
            }
            if let J::Bool(w) = body.get("whitelist_on") {
                if *w != s.settings.whitelist_on {
                    s.settings.whitelist_on = *w;
                    changed.push(if *w { "whitelist on".into() } else { "whitelist off".to_string() });
                }
            }
            if let J::Arr(names) = body.get("whitelist") {
                let list: Vec<String> = names.iter().map(|n| text_of(n, 40)).filter(|n| !n.is_empty()).take(1000).collect();
                if list != s.settings.whitelist {
                    s.settings.whitelist = list;
                    changed.push("whitelist names".into());
                }
            }
            // 1.1.3B59: password, restarts, timed messages, rules.
            if let J::Str(pw) = body.get("password") {
                let pw = super::proto::clean(pw);
                if pw != s.settings.password {
                    changed.push(if pw.is_empty() { "no password".into() } else { "a new password".to_string() });
                    s.settings.password = pw;
                }
            }
            if let J::Str(t) = body.get("restarts") {
                let times = parse_times(t);
                if times != s.settings.restarts {
                    changed.push(if times.is_empty() { "no set restarts".into() } else { format!("restarts at {} UTC", times_text(&times)) });
                    s.settings.restarts = times;
                }
            }
            if let J::Arr(list) = body.get("messages") {
                let list: Vec<String> = list.iter().map(|m| text_of(m, 110)).filter(|m| !m.is_empty()).take(50).collect();
                if list != s.settings.messages {
                    s.settings.messages = list;
                    changed.push("timed messages".into());
                }
            }
            if let Some(n) = body.get("message_every").num() {
                let n = (n.max(0.0) as u32).min(1440);
                if n != s.settings.message_every {
                    s.settings.message_every = n;
                    changed.push(if n == 0 { "timed messages off".into() } else { format!("a timed message every {n} minutes") });
                }
            }
            for (key, what) in [("no_god", "god mode"), ("no_invisible", "invisibility")] {
                if let J::Bool(v) = body.get(key) {
                    let slot = if key == "no_god" { &mut s.settings.no_god } else { &mut s.settings.no_invisible };
                    if *v != *slot {
                        *slot = *v;
                        changed.push(format!("{what} {}", if *v { "not allowed" } else { "allowed" }));
                    }
                }
            }
            let dir = s.data_dir.clone();
            save_settings(&dir, &s.settings);
            drop(s);
            if !changed.is_empty() {
                history(ctx, user, "Changed settings:", &changed.join(", "), "");
            }
            ok()
        }
        ("GET", "/api/history") => json("200 OK", ctx.server.lock().unwrap_or_else(|e| e.into_inner()).history_json()),
        ("GET", "/api/admins") => {
            let p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
            let names: Vec<String> = p.admins.iter().map(|a| esc(&a.user)).collect();
            json("200 OK", format!("{{\"me\":{},\"admins\":[{}]}}", esc(user), names.join(",")))
        }
        ("POST", "/api/admins_add") => {
            let (u, pw) = (body.get("user").str(), body.get("pass").str());
            if !good_user(&u) {
                return fail("400 Bad Request", "A username is 3-24 letters, digits, _ - or .");
            }
            if pw.chars().count() < 8 {
                return fail("400 Bad Request", "A password needs at least 8 characters");
            }
            let mut p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
            if p.admins.iter().any(|a| a.user.eq_ignore_ascii_case(&u)) {
                return fail("409 Conflict", "There's already an admin with that name");
            }
            p.set_password(&u, &pw);
            drop(p);
            history(ctx, user, "Added the admin", &u, "");
            ok()
        }
        ("POST", "/api/admins_remove") => {
            let u = body.get("user").str();
            if u.eq_ignore_ascii_case(user) {
                return fail("400 Bad Request", "You can't remove yourself");
            }
            let mut p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
            let before = p.admins.len();
            p.admins.retain(|a| !a.user.eq_ignore_ascii_case(&u));
            if p.admins.len() == before {
                return fail("404 Not Found", "No such admin");
            }
            p.save();
            p.sessions.retain(|_, (who, _)| !who.eq_ignore_ascii_case(&u));
            drop(p);
            history(ctx, user, "Removed the admin", &u, "");
            ok()
        }
        ("POST", "/api/password") => {
            let (old, new) = (body.get("old").str(), body.get("new").str());
            let mut p = ctx.panel.lock().unwrap_or_else(|e| e.into_inner());
            if p.check(user, &old).is_none() {
                return fail("403 Forbidden", "Your current password is wrong");
            }
            if new.chars().count() < 8 {
                return fail("400 Bad Request", "A password needs at least 8 characters");
            }
            p.set_password(user, &new);
            drop(p);
            history(ctx, user, "Changed their password", "", "");
            ok()
        }
        _ => fail("404 Not Found", "Not found"),
    }
}

/// "2 days", "permanent".
pub fn ban_length(hours: f64) -> String {
    if hours <= 0.0 {
        "permanent".into()
    } else if hours < 48.0 {
        format!("{} hours", hours.round() as u64)
    } else {
        format!("{} days", (hours / 24.0).round() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_and_pbkdf2_match_the_standard_vectors() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            hex(&sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // RFC 7914's PBKDF2-HMAC-SHA256 vector (first 32 bytes).
        assert_eq!(hex(&pbkdf2(b"passwd", b"salt", 1)), "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc");
        assert_ne!(random(), random());
    }

    #[test]
    fn json_is_read_and_written() {
        let j = parse(r#"{"a":"x\"yA","n":-1.5e1,"b":true,"l":["p","q"],"o":{"z":null}}"#).unwrap();
        assert_eq!(j.get("a").str(), "x\"yA");
        assert_eq!(j.get("n").num(), Some(-15.0));
        assert_eq!(j.get("b"), &J::Bool(true));
        assert_eq!(j.get("l"), &J::Arr(vec![J::Str("p".into()), J::Str("q".into())]));
        assert_eq!(j.get("missing"), &J::Null);
        assert!(parse("{\"a\":}").is_none());
        assert!(parse("[[[[[[[[[[[[[[[[[[[1]]]]]]]]]]]]]]]]]]]").is_none());
        assert_eq!(esc("a\"<b\n"), "\"a\\\"\\u003cb\\n\"");
    }

    #[test]
    fn bans_match_by_name_or_address_until_they_end() {
        let b = Ban { id: 1, name: "Jamie".into(), ip: "1.2.3.4".into(), license: "license:ab".into(), reason: "x".into(), by: "a".into(), when: 0, until: 100 };
        assert!(b.matches("jamie", "9.9.9.9", "") && b.matches("Other", "1.2.3.4", "") && !b.matches("Other", "9.9.9.9", "license:cd"));
        assert!(b.matches("Renamed", "8.8.8.8", "license:ab"));
        assert!(b.active(99) && !b.active(100));
        let forever = Ban { until: 0, ..b.clone() };
        assert!(forever.active(u64::MAX));
        let no_ip = Ban { ip: String::new(), ..b };
        let no_ip = Ban { license: String::new(), ..no_ip };
        assert!(!no_ip.matches("x", "", ""));
    }

    #[test]
    fn what_the_panel_keeps_is_written_and_read_back() {
        let dir = Some(std::env::temp_dir().join(format!("odzadmin-test-{}", hex(&random()[..6]))));
        let bans = vec![Ban { id: 3, name: "A\tB".into(), ip: "1.2.3.4".into(), license: "license:12".into(), reason: "line\nbreak".into(), by: "me".into(), when: 5, until: 0 }];
        save_bans(&dir, &bans);
        let back = load_bans(&dir);
        assert_eq!((back[0].id, back[0].name.as_str(), back[0].reason.as_str()), (3, "A B", "line break"));
        let s = Settings {
            motd: "Hi".into(),
            whitelist_on: true,
            whitelist: vec!["Ann".into(), "license:0123456789abcdef0123".into()],
            max_players: 12,
            password: "pw 1".into(),
            restarts: vec![(6, 0), (18, 30)],
            messages: vec!["Be nice".into(), "Join our Discord".into()],
            message_every: 15,
            no_god: true,
            no_invisible: false,
        };
        save_settings(&dir, &s);
        assert_eq!(load_settings(&dir), s);
        assert_eq!(load_bans(&dir)[0].license, "license:12");
        let mut known = HashMap::new();
        known.insert("license:aa".to_string(), Known { license: "license:aa".into(), name: "Ann".into(), first: 1, last: 2, played: 3, joins: 4, notes: "two\nlines".into() });
        save_known(&dir, &known);
        assert_eq!(load_known(&dir), known);
        assert_eq!(parse_times("18:30, 6:00 25:00 x 06:00"), vec![(6, 0), (18, 30)]);
        assert_eq!(times_text(&[(6, 0), (18, 30)]), "06:00, 18:30");
        let mut h = VecDeque::new();
        add_history(&dir, &mut h, Action { when: 1, admin: "me".into(), what: "Kicked".into(), target: "x".into(), reason: "y".into() });
        assert_eq!(load_history(&dir), h);
        let mut p = Panel::load(dir.clone());
        assert!(p.admins.is_empty());
        p.set_password("Boss", "hunter2hunter2");
        let p = Panel::load(dir.clone());
        assert_eq!(p.check("boss", "hunter2hunter2").as_deref(), Some("Boss"));
        assert!(p.check("boss", "wrong").is_none());
        let _ = std::fs::remove_dir_all(dir.unwrap());
        assert!(good_user("Jamie_1") && !good_user("ab") && !good_user("a b c"));
        assert_eq!((ban_length(0.0), ban_length(6.0), ban_length(72.0)), ("permanent".into(), "6 hours".into(), "3 days".into()));
    }
}
