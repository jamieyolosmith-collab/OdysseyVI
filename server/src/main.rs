//! OdysseyVI multiplayer server (OdysseyVI 1.1.3B46; one game of 32 and the server list from 1.1.3B52).
//!
//! A UDP relay: everyone who joins plays together (up to 32); each player's character (where, which way,
//! how fast, their model and vehicle) is passed on at once to everyone else, and the list of players goes
//! to all of them every second. It keeps no game state and talks to nothing but the players' trainers,
//! the launchers asking about it, and the server list. The messages are in
//! `crates/victory-loader/src/mp_proto.rs`, shared with the trainer and the launcher.
//!
//! The server list: every 20 seconds the server tells the list host about itself (its name, port and
//! players), so it shows in everyone's launcher. The server at the list host's address keeps that list
//! and hands it to launchers. `--private` keeps a server off the list.
//!
//! ```text
//! odysseyvi-server [--port 7788] [--bind 0.0.0.0] [--name "My server"] [--private] [--list HOST:PORT]
//!                  [--log FILE]
//! ```
//!
//! The name can also be put in `server-name.txt` beside the server. Open the port for UDP on the machine's
//! firewall (and the host's, on a rented server).

#[path = "../../crates/victory-loader/src/mp_proto.rs"]
#[allow(dead_code)] // the trainer's side of it too
mod proto;

// 1.1.3B58: OdzAdmin, the web admin panel.
mod admin;
mod race;

// 1.1.3B61: server scripts (the resources folder).
mod scripts;

// The launcher's server finder, tested here against a real server.
#[cfg(test)]
#[path = "../../crates/victory-loader/src/mp_find.rs"]
mod mp_find;

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where the server's lines also go (`--log FILE`; 1.1.3B47: a server started with Windows has no window).
static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// The time of day (UTC) a line is stamped with: the standard library has no time zones.
fn clock() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let day = secs % 86_400;
    format!("{:02}:{:02}:{:02} UTC", day / 3600, day % 3600 / 60, day % 60)
}

/// A line to the window and, with `--log`, to the file, stamped with the time (1.1.3B48); 1.1.3B58: and to
/// OdzAdmin's live console.
fn say(line: &str) {
    let line = format!("[{}] {line}", clock());
    println!("{line}");
    admin::keep_line(&line);
    if let Some(f) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = writeln!(f, "{line}");
    }
}

use proto::{
    Event, FAR_EVERY_MS, LISTED_SECS, LIST_CHUNK, Listed, MAX_PLAYERS, Msg, NEAR_METRES, SAME_SEAT_METRES, TIMEOUT_SECS, What, clean,
    clean_server_name,
};

/// The most servers the list keeps.
const LIST_MAX: usize = 500;

/// One player.
#[derive(Debug)]
struct Player {
    id: u16,
    name: String,
    last_heard: Instant,
    last_seq: u32,
    race_waypoint: Option<([f32; 3], Instant)>,
    /// The last of their events written in the window (each comes three times; 1.1.3B51).
    last_event: u32,
    /// 1.1.3B57: where they last were; their vehicle's model and seat, since when; when each other player's
    /// state was last sent to them (far ones go less often); when they were last told their seat is taken.
    at: Option<[f32; 3]>,
    vehicle: u64,
    seat: i8,
    seat_since: Instant,
    sent: HashMap<u16, Instant>,
    told_seat: Option<Instant>,
    /// 1.1.3B58 (OdzAdmin): when they joined, their last state, and their delay (the server's own pings).
    joined_at: Instant,
    last: Option<proto::State>,
    ping_ms: Option<u32>,
    /// 1.1.3B59: their lasting ID ("license:" and their key's hash); since when they've had god mode or
    /// invisibility on (where it isn't allowed); where they last were and when (for teleport alerts).
    license: String,
    god_since: Option<Instant>,
    invisible_since: Option<Instant>,
    was: Option<([f32; 3], Instant)>,
    /// 1.1.3B61: their voice's pieces this second, and since when.
    voice_since: Instant,
    voice_count: u16,
    /// 1.1.3B65: their state bags (scope, a world thing's id or 0, key) -> value: kept here so the others
    /// and the scripts see them, and a player joining gets what is already set.
    bags: HashMap<(u8, u16, String), String>,
}

impl Player {
    fn new(id: u16, name: String, now: Instant) -> Self {
        Player {
            id,
            name,
            last_heard: now,
            last_seq: 0,
            race_waypoint: None,
            last_event: 0,
            at: None,
            vehicle: 0,
            seat: -2,
            seat_since: now,
            sent: HashMap::new(),
            told_seat: None,
            joined_at: now,
            last: None,
            ping_ms: None,
            license: String::new(),
            god_since: None,
            invisible_since: None,
            was: None,
            voice_since: now,
            voice_count: 0,
            bags: HashMap::new(),
        }
    }
}

/// 1.1.3B65: the most state bags one player keeps (each at most [`proto::DATA_MAX`] bytes both ways).
const BAGS_PER_PLAYER: usize = 64;

/// A date and time (UTC) from seconds since 1970: "2026-12-08 13:05 UTC".
fn date(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let secs = unix % 86_400;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", secs / 3600, secs % 3600 / 60)
}

/// What a banned player is told.
fn ban_text(reason: &str, until: u64) -> String {
    if until == 0 { format!("Banned: {reason}") } else { format!("Banned until {}: {reason}", date(until)) }
}

/// Metres between two places.
/// 1.1.3B61: a player's fields in a script's event.
fn player_fields(id: u16, name: &str, license: &str) -> String {
    format!("\"id\":{id},\"name\":{},\"license\":{}", admin::esc(name), admin::esc(license))
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Every player, and (on the list host) every server that has said it's there: what the server knows.
#[derive(Debug)]
struct Server {
    race: Option<race::Race>,
    name: String,
    port: u16,
    players: HashMap<SocketAddr, Player>,
    next_id: u16,
    last_roster: Instant,
    /// 1.1.3B52: the servers that told this one they're there (when it's the list host), by address.
    listed: HashMap<SocketAddr, (Listed, Instant)>,
    /// 1.1.3B58 (OdzAdmin): off the server list; the panel's settings, bans and history (kept in `data_dir`,
    /// none in tests); the server's own messages counted; players online each minute (a day of them); when
    /// players were last pinged.
    private: bool,
    settings: admin::Settings,
    bans: Vec<admin::Ban>,
    history: VecDeque<admin::Action>,
    data_dir: Option<std::path::PathBuf>,
    said: u32,
    counts: VecDeque<u8>,
    last_count: Instant,
    last_ping: Instant,
    started: Instant,
    /// When each address was last said to be turned away.
    turned_away: HashMap<IpAddr, Instant>,
    /// 1.1.3B59: everyone the server has seen (by license); the line for a full server (license, last asked);
    /// alerts for admins (when, text); the restart coming (when, unix) and the warnings given for it; the
    /// timed messages' turn and when the last was said.
    known: HashMap<String, admin::Known>,
    queue: Vec<(String, Instant)>,
    alerts: VecDeque<(u64, String)>,
    restart_at: Option<u64>,
    warned: Vec<u64>,
    next_message: usize,
    last_message: Instant,
    /// 1.1.3B61: scripts running (events are kept for them only then); the events for them (to one script, or
    /// all); the chat commands they've taken (/name → script).
    scripting: bool,
    script_out: VecDeque<(Option<String>, String)>,
    commands: HashMap<String, String>,
}

/// A player's lasting ID from their key: "license:" and the first 20 hex digits of its SHA-256 (the key itself
/// never shown), or none for a key of zeros (an older trainer).
fn license_of(key: &[u8; 16]) -> String {
    if *key == [0; 16] { String::new() } else { format!("license:{}", &admin::hex(&admin::sha256(key))[..20]) }
}

impl Server {
    fn new(name: &str, port: u16, now: Instant) -> Self {
        Server {
            name: clean_server_name(name),
            port,
            players: HashMap::new(),
            next_id: 1,
            race: None,
            last_roster: now,
            listed: HashMap::new(),
            private: false,
            settings: admin::Settings::default(),
            bans: Vec::new(),
            history: VecDeque::new(),
            data_dir: None,
            said: 0,
            counts: VecDeque::new(),
            last_count: now,
            last_ping: now,
            started: now,
            turned_away: HashMap::new(),
            known: HashMap::new(),
            queue: Vec::new(),
            alerts: VecDeque::new(),
            restart_at: None,
            warned: Vec::new(),
            next_message: 0,
            last_message: now,
            scripting: false,
            script_out: VecDeque::new(),
            commands: HashMap::new(),
        }
    }

    /// 1.1.3B65: a script's bag on player `id`: kept ("" removes it) and the message for the others.
    fn set_bag(&mut self, id: u16, scope: u8, ent: u16, key: String, value: String) -> Option<(SocketAddr, Msg)> {
        let (addr, from_id) = self.players.iter_mut().find(|(_, p)| p.id == id).map(|(a, p)| {
            if value.is_empty() {
                p.bags.remove(&(scope, ent, key.clone()));
            } else {
                if p.bags.len() >= BAGS_PER_PLAYER && !p.bags.contains_key(&(scope, ent, key.clone())) {
                    if let Some(oldest) = p.bags.keys().next().cloned() {
                        p.bags.remove(&oldest);
                    }
                }
                p.bags.insert((scope, ent, key.clone()), value.clone());
            }
            (*a, p.id)
        })?;
        Some((addr, Msg::Data { from: from_id, scope, ent, key, value }))
    }

    /// 1.1.3B61: an event for the scripts (one, or all), when there are any.
    fn script_event(&mut self, to: Option<&str>, line: String) {
        if !self.scripting {
            return;
        }
        if self.script_out.len() >= 2000 {
            self.script_out.pop_front();
        }
        self.script_out.push_back((to.map(str::to_string), line));
    }

    /// A player as the scripts see them.
    fn player_json(p: &Player) -> String {
        player_fields(p.id, &p.name, &p.license)
    }

    /// Something a script did, in OdzAdmin's history.
    fn script_history(&mut self, by: &str, what: &str, name: &str, license: &str, reason: &str) {
        let target = if license.is_empty() { name.to_string() } else { format!("{name} ({license})") };
        let a = admin::Action { when: admin::unix_now(), admin: by.into(), what: what.into(), target, reason: reason.into() };
        admin::add_history(&self.data_dir, &mut self.history, a);
    }

    /// 1.1.3B61: a command from a script (a line of its output): done, or the line put in the window.
    fn script_do(&mut self, script: &str, line: &str) -> Vec<(SocketAddr, Msg)> {
        let Some(j) = admin::parse(line).filter(|j| matches!(j.get("do"), admin::J::Str(_))) else {
            say(&format!("[{script}] {line}"));
            return Vec::new();
        };
        let what = j.get("do").str();
        // 1.1.3B65: a script's state bag on a player ({"do":"bag","id":3,"scope":"player","key":"job",
        // "value":"police:3"}; "entity" puts it on one of their world things by id; value "": cleared).
        if what == "bag" {
            if let (admin::J::Num(id), admin::J::Str(scope), admin::J::Str(key)) = (j.get("id"), j.get("scope"), j.get("key")) {
                let value = j.get("value").str();
                let ent = j.get("ent").num().unwrap_or(0.0).clamp(0.0, f64::from(u16::MAX)) as u16;
                let (scope, ent) = match scope.as_str() {
                    "entity" => (proto::DATA_ENTITY, ent),
                    _ => (proto::DATA_PLAYER, 0),
                };
                let id = *id as u16;
                if let Some((addr, msg)) = self.set_bag(id, scope, ent, key.clone(), value.clone()) {
                    return self.to_others(addr, &msg);
                }
            }
            return Vec::new();
        }
        let text: String = j.get("text").str().chars().filter(|c| !c.is_control()).take(110).collect();
        let by = format!("script {script}");
        let player = j.get("id").num().and_then(|id| self.players.iter().find(|(_, p)| f64::from(p.id) == id).map(|(a, p)| (*a, p.name.clone(), p.license.clone())));
        let order = |addr: SocketAddr, kind: u8, at: [f32; 3]| -> Vec<(SocketAddr, Msg)> { (0..3).map(|_| (addr, Msg::Admin { kind, x: at[0], y: at[1], z: at[2] })).collect() };
        match (what.as_str(), player) {
            ("command", _) => {
                let name: String = j.get("name").str().trim_start_matches('/').to_lowercase();
                if name.is_empty() || name.len() > 32 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                    say(&format!("[{script}] a command's name is letters, digits, _ and - (32 at most): {line}"));
                } else {
                    self.commands.insert(name, script.to_string());
                }
                Vec::new()
            }
            ("say", _) if !text.is_empty() => self.server_chat(None, &text),
            ("alert", _) if !text.is_empty() => {
                self.alert(format!("{by}: {text}"));
                Vec::new()
            }
            ("players", _) => {
                let mut all: Vec<&Player> = self.players.values().collect();
                all.sort_by_key(|p| p.id);
                let items: Vec<String> = all
                    .iter()
                    .map(|p| {
                        let at = p.at.unwrap_or([0.0; 3]);
                        format!("{{{},\"x\":{:.2},\"y\":{:.2},\"z\":{:.2}}}", Self::player_json(p), at[0], at[1], at[2])
                    })
                    .collect();
                let reply = format!("{{\"event\":\"players\",\"players\":[{}]}}", items.join(","));
                self.script_event(Some(script), reply);
                Vec::new()
            }
            ("tell", Some((addr, ..))) if !text.is_empty() => self.server_chat(Some(addr), &text),
            ("kick", Some((addr, name, license))) => {
                let reason = if text.is_empty() { j.get("reason").str() } else { text.clone() };
                let reason = if reason.is_empty() { "no reason given".to_string() } else { reason };
                self.script_history(&by, "Kicked", &name, &license, &reason);
                self.kick(addr, &format!("Kicked: {reason}"))
            }
            ("ban", Some((addr, name, license))) => {
                let reason = if text.is_empty() { j.get("reason").str() } else { text.clone() };
                let reason = if reason.is_empty() { "no reason given".to_string() } else { reason };
                let hours = j.get("hours").num().unwrap_or(0.0).clamp(0.0, 24.0 * 3650.0);
                let until = if hours <= 0.0 { 0 } else { admin::unix_now() + (hours * 3600.0) as u64 };
                let ip = if addr.ip().is_loopback() { String::new() } else { addr.ip().to_string() };
                self.add_ban(&name, &ip, &license, &reason, &by, until);
                self.script_history(&by, "Banned", &name, &license, &format!("{reason} ({})", admin::ban_length(hours)));
                self.kick(addr, &ban_text(&reason, until))
            }
            ("teleport", Some((addr, ..))) => {
                let to = match j.get("to").num() {
                    Some(other) => self.players.values().find(|p| f64::from(p.id) == other).and_then(|p| p.at).map(|at| [at[0] + 1.5, at[1], at[2] + 0.5]),
                    None => match (j.get("x").num(), j.get("y").num(), j.get("z").num()) {
                        (Some(x), Some(y), Some(z)) if x.abs() < 1e5 && y.abs() < 1e5 && z.abs() < 1e4 => Some([x as f32, y as f32, z as f32]),
                        _ => None,
                    },
                };
                match to {
                    Some(to) => order(addr, proto::ADMIN_TELEPORT, to),
                    None => {
                        say(&format!("[{script}] teleport where? (\"to\": a player, or x, y and z): {line}"));
                        Vec::new()
                    }
                }
            }
            ("freeze", Some((addr, ..))) => order(addr, proto::ADMIN_FREEZE, [0.0; 3]),
            ("unfreeze", Some((addr, ..))) => order(addr, proto::ADMIN_UNFREEZE, [0.0; 3]),
            ("heal", Some((addr, ..))) => order(addr, proto::ADMIN_HEAL, [0.0; 3]),
            ("tell" | "kick" | "ban" | "teleport" | "freeze" | "unfreeze" | "heal", None) => {
                say(&format!("[{script}] no player with that id: {line}"));
                Vec::new()
            }
            _ => {
                say(&format!("[{script}] not a command (or something's missing): {line}"));
                Vec::new()
            }
        }
    }

    /// 1.1.3B59: an alert for admins (the panel and the window).
    fn alert(&mut self, text: String) {
        say(&format!("Alert: {text}"));
        self.alerts.push_back((admin::unix_now(), text));
        while self.alerts.len() > 200 {
            self.alerts.pop_front();
        }
    }

    /// 1.1.3B59: a player leaving, kept in the player list (their time played).
    fn gone(&mut self, p: &Player, now: Instant) {
        self.leave_race(p.id);
        let leave = format!("{{\"event\":\"leave\",{}}}", Self::player_json(p));
        self.script_event(None, leave);
        if let Some(k) = self.known.get_mut(&p.license) {
            k.played += now.duration_since(p.joined_at).as_secs();
            k.last = admin::unix_now();
            admin::save_known(&self.data_dir, &self.known);
        }
        self.queue.retain(|(l, _)| *l != p.license);
    }

    /// The panel's settings, bans and history read from `dir`, kept there from now on.
    fn keep_in(&mut self, dir: std::path::PathBuf) {
        let d = Some(dir);
        self.settings = admin::load_settings(&d);
        self.bans = admin::load_bans(&d);
        self.history = admin::load_history(&d);
        self.known = admin::load_known(&d);
        self.data_dir = d;
    }

    /// A line from the server itself, to one player or everyone (each sent three times, like players' events).
    fn server_chat(&mut self, to: Option<SocketAddr>, text: &str) -> Vec<(SocketAddr, Msg)> {
        self.said = self.said.wrapping_add(1).max(1);
        let msg = Msg::Relay(Event { from: 0, n: self.said, what: What::Chat(proto::clean_chat(text)) });
        let targets: Vec<SocketAddr> = match to {
            Some(a) => vec![a],
            None => self.players.keys().copied().collect(),
        };
        let mut out = Vec::new();
        for _ in 0..3 {
            out.extend(targets.iter().map(|a| (*a, msg.clone())));
        }
        out
    }

    /// A player put off the server, told why (three times); the roster to the rest.
    fn kick(&mut self, addr: SocketAddr, reason: &str) -> Vec<(SocketAddr, Msg)> {
        let Some(p) = self.players.remove(&addr) else { return Vec::new() };
        self.gone(&p, Instant::now());
        say(&format!("{} was put off the server: {reason} ({} of {MAX_PLAYERS})", p.name, self.players.len()));
        let mut out: Vec<(SocketAddr, Msg)> = (0..3).map(|_| (addr, Msg::Refused { reason: reason.to_string() })).collect();
        out.extend(self.roster());
        out
    }

    fn add_ban(&mut self, name: &str, ip: &str, license: &str, reason: &str, by: &str, until: u64) {
        let id = self.bans.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        self.bans.push(admin::Ban {
            id,
            name: name.into(),
            ip: ip.into(),
            license: license.into(),
            reason: reason.into(),
            by: by.into(),
            when: admin::unix_now(),
            until,
        });
        admin::save_bans(&self.data_dir, &self.bans);
    }

    /// Why a player can't join, if they can't: banned, wrong password, not on the whitelist (by name or
    /// license), or full (1.1.3B59: then they wait in line, and the first in line gets the next place).
    fn refusal(&mut self, name: &str, ip: &str, license: &str, password: &str, now: Instant) -> Option<String> {
        let unix = admin::unix_now();
        if let Some(b) = self.bans.iter().find(|b| b.active(unix) && b.matches(name, ip, license)) {
            return Some(ban_text(&b.reason, b.until));
        }
        if !self.settings.password.is_empty() && password != self.settings.password {
            return Some(if password.is_empty() { "Password needed: this server has one".into() } else { "Password wrong for this server".into() });
        }
        if self.settings.whitelist_on && !self.settings.whitelist.iter().any(|w| w.eq_ignore_ascii_case(name) || (!license.is_empty() && w == license)) {
            return Some(format!("This server is whitelisted: ask an admin to add {name}"));
        }
        let most = self.settings.max_players.clamp(1, MAX_PLAYERS);
        // The line: those who stopped asking (15 s) leave it; newcomers join its end (by license, else name).
        let who = if license.is_empty() { format!("name:{name}") } else { license.to_string() };
        self.queue.retain(|(_, t)| now.duration_since(*t) < Duration::from_secs(15));
        let free = most.saturating_sub(self.players.len());
        let place = match self.queue.iter().position(|(l, _)| *l == who) {
            Some(at) => {
                self.queue[at].1 = now;
                at
            }
            None if free > 0 && self.queue.is_empty() => return None,
            None => {
                self.queue.push((who.clone(), now));
                self.queue.len() - 1
            }
        };
        if place < free {
            self.queue.remove(place);
            return None;
        }
        Some(format!("The server is full ({most} players): you're {} of {} in line", place + 1, self.queue.len()))
    }

    /// The dashboard and players, for the panel.
    fn panel_json(&self, admin_started: Instant, game_port: u16) -> String {
        let now = Instant::now();
        let mut players: Vec<(&SocketAddr, &Player)> = self.players.iter().collect();
        players.sort_by_key(|(_, p)| p.id);
        let list: Vec<String> = players
            .iter()
            .map(|(a, p)| {
                let st = p.last.unwrap_or_default();
                format!(
                    "{{\"id\":{},\"license\":{},\"name\":{},\"ip\":{},\"ping\":{},\"online\":{},\"health\":{},\"wanted\":{},\"vehicle\":{},\"dead\":{},\"x\":{:.1},\"y\":{:.1},\"z\":{:.1}}}",
                    p.id,
                    admin::esc(&p.license),
                    admin::esc(&p.name),
                    admin::esc(&a.ip().to_string()),
                    p.ping_ms.map_or("null".into(), |m| m.to_string()),
                    now.duration_since(p.joined_at).as_secs(),
                    st.health,
                    st.wanted,
                    st.vehicle != 0,
                    st.flags & proto::FLAG_DEAD != 0,
                    if st.x.is_finite() { st.x } else { 0.0 },
                    if st.y.is_finite() { st.y } else { 0.0 },
                    if st.z.is_finite() { st.z } else { 0.0 },
                )
            })
            .collect();
        let counts: Vec<String> = self.counts.iter().map(u8::to_string).collect();
        let now_unix = admin::unix_now();
        format!(
            "{{\"restart_in\":{},\"alerts\":{},\"name\":{},\"port\":{game_port},\"protocol\":{},\"uptime\":{},\"max\":{},\"private\":{},\"whitelist_on\":{},\"bans\":{},\"bytes_in\":{},\"bytes_out\":{},\"counts\":[{}],\"players\":[{}]}}",
            self.restart_at.map_or("null".to_string(), |at| at.saturating_sub(now_unix).to_string()),
            self.alerts.len(),
            admin::esc(&self.name),
            proto::VERSION,
            admin_started.elapsed().as_secs().max(now.duration_since(self.started).as_secs()),
            self.settings.max_players.clamp(1, MAX_PLAYERS),
            self.private,
            self.settings.whitelist_on,
            self.bans.iter().filter(|b| b.active(now_unix)).count(),
            admin::BYTES_IN.load(std::sync::atomic::Ordering::Relaxed),
            admin::BYTES_OUT.load(std::sync::atomic::Ordering::Relaxed),
            counts.join(","),
            list.join(","),
        )
    }

    /// 1.1.3B59: alerts for admins, newest first.
    fn alerts_json(&self) -> String {
        let list: Vec<String> = self.alerts.iter().rev().map(|(when, text)| format!("{{\"when\":{when},\"text\":{}}}", admin::esc(text))).collect();
        format!("{{\"alerts\":[{}]}}", list.join(","))
    }

    /// 1.1.3B59: everyone the server has seen, the latest first (at most 2000), with whether they're on now.
    fn known_json(&self) -> String {
        let mut list: Vec<&admin::Known> = self.known.values().collect();
        list.sort_by(|a, b| b.last.cmp(&a.last));
        let on: HashMap<&str, u16> = self.players.values().map(|p| (p.license.as_str(), p.id)).collect();
        let now_unix = admin::unix_now();
        let items: Vec<String> = list
            .iter()
            .take(2000)
            .map(|k| {
                let banned = self.bans.iter().any(|b| b.active(now_unix) && !b.license.is_empty() && b.license == k.license);
                format!(
                    "{{\"license\":{},\"name\":{},\"first\":{},\"last\":{},\"played\":{},\"joins\":{},\"notes\":{},\"online\":{},\"banned\":{}}}",
                    admin::esc(&k.license),
                    admin::esc(&k.name),
                    k.first,
                    k.last,
                    k.played,
                    k.joins,
                    admin::esc(&k.notes),
                    on.get(k.license.as_str()).map_or("null".to_string(), |id| id.to_string()),
                    banned
                )
            })
            .collect();
        format!("{{\"players\":[{}]}}", items.join(","))
    }

    fn bans_json(&self) -> String {
        let now = admin::unix_now();
        let list: Vec<String> = self
            .bans
            .iter()
            .rev()
            .map(|b| {
                format!(
                    "{{\"id\":{},\"name\":{},\"ip\":{},\"license\":{},\"reason\":{},\"by\":{},\"when\":{},\"until\":{},\"active\":{}}}",
                    b.id,
                    admin::esc(&b.name),
                    admin::esc(&b.ip),
                    admin::esc(&b.license),
                    admin::esc(&b.reason),
                    admin::esc(&b.by),
                    b.when,
                    b.until,
                    b.active(now)
                )
            })
            .collect();
        format!("{{\"bans\":[{}]}}", list.join(","))
    }

    fn settings_json(&self) -> String {
        let names: Vec<String> = self.settings.whitelist.iter().map(|n| admin::esc(n)).collect();
        format!(
            "{{\"name\":{},\"motd\":{},\"max_players\":{},\"private\":{},\"whitelist_on\":{},\"whitelist\":[{}],\"has_password\":{},\"restarts\":{},\"messages\":[{}],\"message_every\":{},\"no_god\":{},\"no_invisible\":{}}}",
            admin::esc(&self.name),
            admin::esc(&self.settings.motd),
            self.settings.max_players,
            self.private,
            self.settings.whitelist_on,
            names.join(","),
            !self.settings.password.is_empty(),
            admin::esc(&admin::times_text(&self.settings.restarts)),
            self.settings.messages.iter().map(|m| admin::esc(m)).collect::<Vec<_>>().join(","),
            self.settings.message_every,
            self.settings.no_god,
            self.settings.no_invisible
        )
    }

    fn history_json(&self) -> String {
        let list: Vec<String> = self
            .history
            .iter()
            .rev()
            .take(500)
            .map(|a| {
                format!(
                    "{{\"when\":{},\"admin\":{},\"what\":{},\"target\":{},\"reason\":{}}}",
                    a.when,
                    admin::esc(&a.admin),
                    admin::esc(&a.what),
                    admin::esc(&a.target),
                    admin::esc(&a.reason)
                )
            })
            .collect();
        format!("{{\"history\":[{}]}}", list.join(","))
    }

    /// "Running: 3 of 32 players (up 1h 05m)", for the heartbeat line; how many servers are listed when
    /// any are.
    fn heartbeat(&self, up: Duration) -> String {
        let m = up.as_secs() / 60;
        let listed = if self.listed.is_empty() { String::new() } else { format!(", {} servers listed", self.listed.len()) };
        format!("Running: {} of {MAX_PLAYERS} players{listed} (up {}h {:02}m)", self.players.len(), m / 60, m % 60)
    }

    /// The roster, to everyone.
    fn roster(&self) -> Vec<(SocketAddr, Msg)> {
        let mut list: Vec<(u16, String)> = self.players.values().map(|p| (p.id, p.name.clone())).collect();
        list.sort_unstable();
        let msg = Msg::Roster(list);
        self.players.keys().map(|a| (*a, msg.clone())).collect()
    }

    /// A message to everyone but `from`.
    fn to_others(&self, from: SocketAddr, msg: &Msg) -> Vec<(SocketAddr, Msg)> {
        self.players.keys().filter(|a| **a != from).map(|a| (*a, msg.clone())).collect()
    }

    /// A number no one on the server has.
    fn fresh_id(&mut self) -> u16 {
        loop {
            let id = self.next_id;
            self.next_id = self.next_id.checked_add(1).unwrap_or(1).max(1);
            if !self.players.values().any(|p| p.id == id) {
                return id;
            }
        }
    }

    fn count(&self) -> u8 {
        self.players.len().min(255) as u8
    }

    /// This server as an announcement to the list host.
    fn announcement(&self) -> Msg {
        Msg::Announce { name: self.name.clone(), port: self.port, players: self.count(), max: MAX_PLAYERS as u8 }
    }

    /// The list as datagrams: this server first (as 0.0.0.0: the address it was asked at), then every server
    /// heard from lately, 16 to a datagram.
    fn list(&self, t: u64, now: Instant) -> Vec<Msg> {
        let mut all = vec![Listed { ip: [0; 4], port: self.port, name: self.name.clone(), players: self.count(), max: MAX_PLAYERS as u8 }];
        let mut others: Vec<&Listed> = self
            .listed
            .values()
            .filter(|(_, when)| now.duration_since(*when) < Duration::from_secs(LISTED_SECS))
            .map(|(l, _)| l)
            .collect();
        others.sort_by(|a, b| b.players.cmp(&a.players).then_with(|| a.name.cmp(&b.name)));
        all.extend(others.into_iter().cloned());
        all.chunks(LIST_CHUNK).map(|c| Msg::List { t, servers: c.to_vec() }).collect()
    }

    /// What to send, for one datagram that came in.
    fn handle(&mut self, from: SocketAddr, msg: Msg, now: Instant) -> Vec<(SocketAddr, Msg)> {
        match msg {
            Msg::Hello { name, key, password, .. } => {
                let name = clean(&name);
                let license = license_of(&key);
                if name.is_empty() {
                    return vec![(from, Msg::Refused { reason: "A name is needed".into() })];
                }
                if let Some(p) = self.players.get_mut(&from) {
                    // Already in (a Welcome was lost): say so again.
                    p.last_heard = now;
                    let id = p.id;
                    return vec![(from, Msg::Welcome { id, players: self.count() })];
                }
                // 1.1.3B58: banned, not on the whitelist, or full (OdzAdmin's settings; 32 at most).
                if let Some(why) = self.refusal(&name, &from.ip().to_string(), &license, &password, now) {
                    // Said once a minute an address (their game asks again every few seconds).
                    let quiet = self.turned_away.get(&from.ip()).is_some_and(|t| now.duration_since(*t) < Duration::from_secs(60));
                    if !quiet {
                        self.turned_away.retain(|_, t| now.duration_since(*t) < Duration::from_secs(60));
                        self.turned_away.insert(from.ip(), now);
                        say(&format!("{name} from {from} was turned away: {why}"));
                    }
                    return vec![(from, Msg::Refused { reason: why })];
                }
                let id = self.fresh_id();
                let mut player = Player::new(id, name.clone(), now);
                player.license = license.clone();
                self.players.insert(from, player);
                // 1.1.3B59: the player list (first and last seen, joins, time played).
                if !license.is_empty() {
                    let unix = admin::unix_now();
                    let k = self.known.entry(license.clone()).or_insert_with(|| admin::Known {
                        license: license.clone(),
                        name: name.clone(),
                        first: unix,
                        last: unix,
                        played: 0,
                        joins: 0,
                        notes: String::new(),
                    });
                    k.name = name.clone();
                    k.last = unix;
                    k.joins += 1;
                    admin::save_known(&self.data_dir, &self.known);
                }
                say(&format!("{name} joined as player {id} from {from} ({} of {MAX_PLAYERS})", self.players.len()));
                if let Some(p) = self.players.get(&from) {
                    let join = format!("{{\"event\":\"join\",{}}}", Self::player_json(p));
                    self.script_event(None, join);
                }
                let mut out = vec![(from, Msg::Welcome { id, players: self.count() })];
                out.extend(self.roster());
                // 1.1.3B65: every bag already set, so what was set before they joined is on from the start.
                let held: Vec<(u16, u8, u16, String, String)> = self
                    .players
                    .values()
                    .flat_map(|q| q.bags.iter().map(move |((scope, ent, key), v)| (q.id, *scope, *ent, key.clone(), v.clone())))
                    .collect();
                for (owner, scope, ent, key, value) in held {
                    out.push((from, Msg::Data { from: owner, scope, ent, key, value }));
                }
                // 1.1.3B58: the message of the day, to them.
                if !self.settings.motd.is_empty() {
                    let motd = self.settings.motd.clone();
                    out.extend(self.server_chat(Some(from), &motd));
                }
                out
            }
            Msg::State(mut state) => {
                let Some(p) = self.players.get_mut(&from) else {
                    // Not joined (the server restarted, or they timed out): they must say hello again.
                    return vec![(from, Msg::Refused { reason: "Not joined: joining again".into() })];
                };
                p.last_heard = now;
                // Late ones are dropped (UDP can reorder); a trainer that started again counts from 0.
                if state.seq <= p.last_seq && p.last_seq - state.seq < 1000 {
                    return Vec::new();
                }
                p.last_seq = state.seq;
                state.id = p.id;
                // 1.1.3B61: a death, for the scripts.
                let died = state.flags & proto::FLAG_DEAD != 0 && p.last.is_some_and(|l| l.flags & proto::FLAG_DEAD == 0);
                p.last = Some(state);
                if died {
                    let line = format!("{{\"event\":\"died\",{}}}", Self::player_json(p));
                    self.script_event(None, line);
                }
                let Some(p) = self.players.get_mut(&from) else { return Vec::new() };
                // 1.1.3B59: the server's rules (god mode, invisibility) and teleport alerts.
                let (no_god, no_invisible) = (self.settings.no_god, self.settings.no_invisible);
                let mut rule_out = Vec::new();
                let mut alerts = Vec::new();
                for (on, since, what, allowed) in [
                    (state.moves & proto::MOVE_GOD != 0, &mut p.god_since, "God mode", !no_god),
                    (state.moves & proto::MOVE_INVISIBLE != 0, &mut p.invisible_since, "Invisibility", !no_invisible),
                ] {
                    match (on && !allowed, *since) {
                        (true, None) => {
                            *since = Some(now);
                            rule_out.push(format!("WARNING: {what} isn't allowed on this server: turn it off within 30 seconds"));
                            alerts.push(format!("{} has {} on (not allowed): warned", p.name, what.to_lowercase()));
                        }
                        (true, Some(t)) if now.duration_since(t) >= Duration::from_secs(30) => {
                            *since = None;
                            rule_out.push(format!("Kicked: {what} isn't allowed on this server"));
                        }
                        (false, Some(_)) => *since = None,
                        _ => {}
                    }
                }
                let here_now = [state.x, state.y, state.z];
                if let Some((before, when)) = p.was {
                    let secs = now.duration_since(when).as_secs_f32().max(0.05);
                    let metres = apart(before, here_now);
                    if metres > 150.0 && metres / secs > 250.0 && here_now.iter().all(|v| v.is_finite()) {
                        alerts.push(format!("{} moved {:.0} m in {:.1} s (teleported?)", p.name, metres, secs));
                    }
                }
                if here_now.iter().all(|v| v.is_finite()) {
                    p.was = Some((here_now, now));
                }
                let name_now = p.name.clone();
                for a in alerts {
                    self.alert(a);
                }
                let mut early = Vec::new();
                for line in rule_out {
                    if line.starts_with("Kicked") {
                        self.alert(format!("{name_now} was kicked by the server's rules: {line}"));
                        return self.kick(from, &line);
                    }
                    early.extend(self.server_chat(Some(from), &line));
                }
                let Some(p) = self.players.get_mut(&from) else { return early };
                let here = [state.x, state.y, state.z];
                if here.iter().all(|v| v.is_finite()) {
                    p.at = Some(here);
                }
                let seat = if state.vehicle == 0 { -2 } else { state.seat };
                if (state.vehicle, seat) != (p.vehicle, p.seat) {
                    p.vehicle = state.vehicle;
                    p.seat = seat;
                    p.seat_since = now;
                }
                let (id, since) = (p.id, p.seat_since);
                let mut out = early;
                if self.race_finish(&state, now) {
                    out.extend(self.server_chat(None, &format!("{name_now} won the street race!")));
                }
                // 1.1.3B57: two in one seat of one vehicle: the later one is told to move (every 2 s while so).
                if seat != -2 {
                    let first = self
                        .players
                        .values()
                        .filter(|q| q.id != id && q.vehicle == state.vehicle && q.seat == seat)
                        .filter(|q| q.at.is_some_and(|a| apart(a, here) < SAME_SEAT_METRES))
                        .find(|q| q.seat_since < since || (q.seat_since == since && q.id < id))
                        .map(|q| q.id);
                    if let (Some(by), Some(p)) = (first, self.players.get_mut(&from)) {
                        if p.told_seat.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2)) {
                            p.told_seat = Some(now);
                            say(&format!("{} is in player {by}'s seat; told to move", p.name));
                            out.push((from, Msg::SeatTaken { by }));
                        }
                    }
                }
                // 1.1.3B57: to the players near them every time; to those further, twice a second.
                let msg = Msg::Other(state);
                for (addr, q) in self.players.iter_mut() {
                    if *addr == from {
                        continue;
                    }
                    let near = q.at.is_none_or(|a| apart(a, here) <= NEAR_METRES) || !here.iter().all(|v| v.is_finite());
                    let due = q.sent.get(&id).is_none_or(|t| now.duration_since(*t) >= Duration::from_millis(FAR_EVERY_MS));
                    if near || due {
                        q.sent.insert(id, now);
                        out.push((*addr, msg.clone()));
                    }
                }
                out
            }
            Msg::Event(e) => {
                let Some(p) = self.players.get_mut(&from) else {
                    return vec![(from, Msg::Refused { reason: "Not joined: joining again".into() })];
                };
                p.last_heard = now;
                // Each new event once in the window (1.1.3B51): chat lines in full, spawns in short.
                let fresh = e.n > p.last_event || p.last_event - e.n > 1000;
                if fresh {
                    p.last_event = e.n;
                    match &e.what {
                        What::Chat(text) => say(&format!("{}: {}", p.name, text)),
                        What::Spawn { kind, .. } => {
                            say(&format!("{} spawned a {}", p.name, if *kind == proto::SPAWN_PERSON { "person" } else { "vehicle" }))
                        }
                        What::Unspawn => say(&format!("{} cleared what they spawned", p.name)),
                        // 1.1.3B55: hits and markers pass quietly (they come often).
                        What::Hit { .. } | What::Ping { .. } | What::WorldHit { .. } | What::Throw { .. } => {}
                        // 1.1.3B65: a script's own event goes to the scripts (and on to the players below).
                        What::Custom { .. } => {}
                    }
                }
                if fresh && let What::Ping { kind: proto::PING_WAYPOINT, x, y, z } = e.what {
                    let at = [x, y, z];
                    if at.iter().all(|v| v.is_finite()) { p.race_waypoint = Some((at, now)); }
                }
                let (id, name, license) = (p.id, p.name.clone(), p.license.clone());
                // 1.1.3B61: chat for the scripts; a command one of them took (/name …) goes to it alone.
                if let What::Chat(text) = &e.what {
                    let who = player_fields(id, &name, &license);
                    if let Some(c) = text.strip_prefix('/') {
                        let (cmd, args) = c.split_once(' ').unwrap_or((c, ""));
                        if let Some(script) = self.commands.get(&cmd.to_lowercase()).cloned() {
                            if fresh {
                                let line = format!("{{\"event\":\"command\",{who},\"command\":{},\"args\":{}}}", admin::esc(&cmd.to_lowercase()), admin::esc(args.trim()));
                                self.script_event(Some(&script), line);
                            }
                            return Vec::new();
                        }
                        if cmd.eq_ignore_ascii_case("race") {
                            return if fresh { self.race_command(from, args, now) } else { Vec::new() };
                        }
                    }
                    if fresh {
                        self.script_event(None, format!("{{\"event\":\"chat\",{who},\"text\":{}}}", admin::esc(text)));
                    }
                }
                // 1.1.3B65: a script's own event, for the server's scripts.
                if fresh {
                    if let What::Custom { kind, text } = &e.what {
                        let who = player_fields(id, &name, &license);
                        self.script_event(
                            None,
                            format!("{{\"event\":\"custom\",{who},\"kind\":{},\"text\":{}}}", admin::esc(kind), admin::esc(text)),
                        );
                    }
                }
                let relay = Msg::Relay(Event { from: id, n: e.n, what: e.what });
                self.to_others(from, &relay)
            }
            // 1.1.3B65: a state bag (a script keeping data on a player or one of their world things): kept
            // here, given to the scripts, and passed to the other players.
            Msg::Data { from: 0, scope, ent, key, value } => {
                let Some(p) = self.players.get_mut(&from) else { return Vec::new() };
                p.last_heard = now;
                let (id, name, license) = (p.id, p.name.clone(), p.license.clone());
                // A player's own bags replace the one before; past the cap the one held longest goes (a bag
                // is small, and the script that keeps it states it again).
                if p.bags.len() >= BAGS_PER_PLAYER && !p.bags.contains_key(&(scope, ent, key.clone())) {
                    if let Some(oldest) = p.bags.keys().next().cloned() {
                        p.bags.remove(&oldest);
                    }
                }
                p.bags.insert((scope, ent, key.clone()), value.clone());
                let who = player_fields(id, &name, &license);
                self.script_event(
                    None,
                    format!(
                        "{{\"event\":\"bag\",{who},\"scope\":{scope},\"ent\":{ent},\"key\":{},\"value\":{}}}",
                        admin::esc(&key),
                        admin::esc(&value)
                    ),
                );
                let msg = Msg::Data { from: id, scope, ent, key, value };
                self.to_others(from, &msg)
            }
            // A bag already carrying a number is the server's own (it only ever hears a player's as 0).
            Msg::Data { .. } => Vec::new(),
            Msg::Ping(t) => {
                if let Some(p) = self.players.get_mut(&from) {
                    p.last_heard = now;
                }
                vec![(from, Msg::Pong(t))]
            }
            Msg::Bye => match self.players.remove(&from) {
                Some(p) => {
                    self.gone(&p, now);
                    say(&format!("{} left ({} of {MAX_PLAYERS})", p.name, self.players.len()));
                    self.roster()
                }
                None => Vec::new(),
            },
            // 1.1.3B60: the world things a player's game made, to the players near them (within the near range).
            Msg::World { things, .. } => {
                let Some(p) = self.players.get_mut(&from) else { return Vec::new() };
                p.last_heard = now;
                let (id, here) = (p.id, p.at);
                let msg = Msg::World { from: id, things };
                self.players
                    .iter()
                    .filter(|(a, q)| **a != from && match (here, q.at) {
                        (Some(h), Some(t)) => apart(h, t) <= NEAR_METRES,
                        _ => false,
                    })
                    .map(|(a, _)| (*a, msg.clone()))
                    .collect()
            }
            // 1.1.3B61: a piece of a player's voice, to the players near enough to hear it (30 a second at most).
            Msg::Voice { seq, data, .. } => {
                let Some(p) = self.players.get_mut(&from) else { return Vec::new() };
                p.last_heard = now;
                if now.duration_since(p.voice_since) >= Duration::from_secs(1) {
                    (p.voice_since, p.voice_count) = (now, 0);
                }
                p.voice_count += 1;
                let (id, here) = (p.id, p.at);
                if p.voice_count > 30 || data.is_empty() {
                    return Vec::new();
                }
                let Some(here) = here else { return Vec::new() };
                let msg = Msg::Voice { from: id, seq, data };
                self.players
                    .iter()
                    .filter(|(a, q)| **a != from && q.at.is_some_and(|t| apart(here, t) <= proto::VOICE_METRES + 10.0))
                    .map(|(a, _)| (*a, msg.clone()))
                    .collect()
            }
            // 1.1.3B58: a player answering the server's own ping (their delay, for OdzAdmin).
            Msg::Pong(t) => {
                if let Some(p) = self.players.get_mut(&from) {
                    p.last_heard = now;
                    let ms = (now.duration_since(self.started).as_millis() as u64).saturating_sub(t);
                    if ms < 60_000 {
                        p.ping_ms = Some(ms as u32);
                    }
                }
                Vec::new()
            }
            // 1.1.3B52: the server list.
            Msg::InfoQuery(t) => vec![(
                from,
                Msg::Info { t, name: self.name.clone(), players: self.count(), max: self.settings.max_players.clamp(1, MAX_PLAYERS) as u8, locked: !self.settings.password.is_empty() },
            )],
            Msg::Announce { name, port, players, max } => {
                let IpAddr::V4(ip) = from.ip() else { return Vec::new() };
                if port == 0 {
                    return Vec::new();
                }
                let key = SocketAddr::from((ip, port));
                if !self.listed.contains_key(&key) {
                    // Old ones make way first; a full list takes no more.
                    self.listed.retain(|_, (_, when)| now.duration_since(*when) < Duration::from_secs(LISTED_SECS));
                    if self.listed.len() >= LIST_MAX {
                        return Vec::new();
                    }
                    say(&format!("Listed: {} at {key}", clean_server_name(&name)));
                }
                let entry = Listed { ip: ip.octets(), port, name: clean_server_name(&name), players, max };
                self.listed.insert(key, (entry, now));
                Vec::new()
            }
            Msg::ListQuery(t) => self.list(t, now).into_iter().map(|m| (from, m)).collect(),
            // Only a server sends these.
            Msg::Welcome { .. }
            | Msg::Refused { .. }
            | Msg::Other(_)
            | Msg::Roster(_)
            | Msg::Relay(_)
            | Msg::Info { .. }
            | Msg::List { .. }
            | Msg::SeatTaken { .. }
            | Msg::Pings(_)
            | Msg::Admin { .. } => {
                Vec::new()
            }
        }
    }

    /// Once in a while: players not heard from dropped, and the roster sent (each second).
    fn sweep(&mut self, now: Instant) -> Vec<(SocketAddr, Msg)> {
        let quiet: Vec<SocketAddr> = self
            .players
            .iter()
            .filter(|(_, p)| now.duration_since(p.last_heard) > Duration::from_secs(TIMEOUT_SECS))
            .map(|(a, _)| *a)
            .collect();
        for a in &quiet {
            if let Some(p) = self.players.remove(a) {
                self.gone(&p, now);
                say(&format!("{} timed out ({} of {MAX_PLAYERS})", p.name, self.players.len()));
            }
        }
        let mut out = Vec::new();
        // 1.1.3B58: each player pinged every 5 s (their delay), and how many are on counted each minute.
        if now.duration_since(self.last_ping) >= Duration::from_secs(5) {
            self.last_ping = now;
            let t = now.duration_since(self.started).as_millis() as u64;
            out.extend(self.players.keys().map(|a| (*a, Msg::Ping(t))));
        }
        if now.duration_since(self.last_count) >= Duration::from_secs(60) {
            self.last_count = now;
            self.counts.push_back(self.count());
            while self.counts.len() > 1440 {
                self.counts.pop_front();
            }
        }
        if now.duration_since(self.last_roster) < Duration::from_secs(1) {
            return out;
        }
        self.last_roster = now;
        if self.race.as_ref().is_some_and(|r| now >= r.expires) {
            self.race = None;
            out.extend(self.server_chat(None, "The street race expired."));
        }
        // 1.1.3B57: who was last sent whom, only for players still here.
        let ids: Vec<u16> = self.players.values().map(|p| p.id).collect();
        for p in self.players.values_mut() {
            p.sent.retain(|id, _| ids.contains(id));
        }
        self.listed.retain(|_, (_, when)| now.duration_since(*when) < Duration::from_secs(LISTED_SECS));
        out.extend(self.roster());
        // 1.1.3B59: everyone's delay to everyone (the scoreboard), restarts and timed messages.
        let pings: Vec<(u16, u16)> = self.players.values().map(|p| (p.id, p.ping_ms.unwrap_or(0).min(9999) as u16)).collect();
        let pings = Msg::Pings(pings);
        out.extend(self.players.keys().map(|a| (*a, pings.clone())));
        out.extend(self.restarts(admin::unix_now()));
        if self.settings.message_every > 0
            && !self.settings.messages.is_empty()
            && now.duration_since(self.last_message) >= Duration::from_secs(u64::from(self.settings.message_every) * 60)
        {
            self.last_message = now;
            let line = self.settings.messages[self.next_message % self.settings.messages.len()].clone();
            self.next_message = self.next_message.wrapping_add(1);
            out.extend(self.server_chat(None, &line));
        }
        out
    }

    /// 1.1.3B59: restarts: the next set time (or one asked for) counted down in the chat (15, 10, 5 and 1
    /// minutes, 10 seconds), then everyone is put off to join again at once (their games do by themselves).
    fn restarts(&mut self, unix: u64) -> Vec<(SocketAddr, Msg)> {
        let mut out = Vec::new();
        if self.restart_at.is_none() {
            let day = unix - unix % 86_400;
            for (h, m) in self.settings.restarts.clone() {
                for at in [day + u64::from(h) * 3600 + u64::from(m) * 60, day + 86_400 + u64::from(h) * 3600 + u64::from(m) * 60] {
                    if at > unix && at - unix <= 15 * 60 + 1 {
                        self.restart_at = Some(at);
                        self.warned.clear();
                    }
                }
            }
        }
        let Some(at) = self.restart_at else { return out };
        let left = at.saturating_sub(unix);
        for mark in [900u64, 600, 300, 60, 10] {
            if left <= mark && !self.warned.contains(&mark) {
                self.warned.push(mark);
                if left > mark.saturating_sub(30) {
                    let when = if mark >= 60 { format!("{} minute{}", mark / 60, if mark == 60 { "" } else { "s" }) } else { format!("{mark} seconds") };
                    out.extend(self.server_chat(None, &format!("The server restarts in {when}")));
                }
            }
        }
        if left == 0 {
            self.restart_at = None;
            self.warned.clear();
            say("Restarting: everyone joins again");
            self.alert("The server restarted (as set)".into());
            let all: Vec<SocketAddr> = self.players.keys().copied().collect();
            for a in all {
                out.extend(self.kick(a, "Server restarting: joining again in a moment"));
            }
        }
        out
    }
}

/// The server's name: `--name`, else the first line of `server-name.txt` beside the server, else
/// "OdysseyVI server".
fn server_name(given: Option<String>) -> String {
    if let Some(n) = given {
        return clean_server_name(&n);
    }
    let beside = std::env::current_exe().ok().map(|e| e.with_file_name("server-name.txt"));
    let text = beside.and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    clean_server_name(text.lines().next().unwrap_or(""))
}

fn main() {
    let mut port = proto::PORT;
    let mut bind = "0.0.0.0".to_string();
    let mut name: Option<String> = None;
    let mut list_host = Some(proto::LIST_HOST.to_string());
    let mut private = false;
    // 1.1.3B58: OdzAdmin's port (0: off).
    let mut admin_port = admin::PORT;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or(port),
            "--bind" => bind = args.next().unwrap_or(bind),
            "--name" => name = args.next(),
            "--private" => private = true,
            "--admin-port" => admin_port = args.next().and_then(|v| v.parse().ok()).unwrap_or(admin_port),
            "--no-admin" => admin_port = 0,
            "--list" => list_host = args.next().or(list_host),
            // Before 1.1.3B52 a server had rooms; the setting is taken and has no effect.
            "--rooms" => {
                args.next();
            }
            "--log" => {
                if let Some(path) = args.next() {
                    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                        Ok(f) => *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(f),
                        Err(e) => eprintln!("couldn't open the log {path}: {e}"),
                    }
                }
            }
            "--help" | "-h" => {
                println!(
                    "odysseyvi-server [--port {}] [--bind 0.0.0.0] [--name \"My server\"] [--private] [--list HOST:PORT] [--log FILE] [--admin-port {}] [--no-admin]",
                    proto::PORT,
                    admin::PORT
                );
                return;
            }
            other => eprintln!("not known, ignored: {other}"),
        }
    }
    let name = server_name(name);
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
    say(&format!("OdysseyVI multiplayer server \"{name}\" (protocol {}) on {bind}:{port} (UDP), up to {MAX_PLAYERS} players", proto::VERSION));
    match (&list_host, private) {
        (Some(host), false) => say(&format!("On the server list (telling {host} every {} s; --private keeps it off)", proto::ANNOUNCE_SECS)),
        _ => say("Private: not on the server list (players add it by its address)"),
    }
    let started = Instant::now();
    let mut made = Server::new(&name, port, started);
    made.private = private;
    // 1.1.3B58: OdzAdmin's bans, whitelist, settings and history, in the odzadmin folder beside the server.
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("odzadmin"))) {
        made.keep_in(dir);
    }
    // 1.1.3B61: the scripts in the resources folder beside the server, started.
    let mut scripts = match std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("resources"))) {
        Some(dir) => scripts::Scripts::start(&dir, &name),
        None => scripts::Scripts::start(std::path::Path::new("resources"), &name),
    };
    if scripts.any() {
        made.scripting = true;
        let names: Vec<String> = scripts.names().into_iter().map(|(n, _)| n).collect();
        say(&format!("Scripts (the resources folder): {}", names.join(", ")));
    }
    let server = Arc::new(Mutex::new(made));
    let socket = Arc::new(socket);
    if admin_port != 0 {
        let dir = server.lock().unwrap_or_else(|e| e.into_inner()).data_dir.clone();
        admin::start(&bind, admin_port, Arc::clone(&server), Arc::clone(&socket), port, dir);
    }
    // 1.1.3B48: a line every 30 seconds, so a window watching the server (or its log) shows it's alive.
    let mut last_beat = started;
    say(&server.lock().unwrap_or_else(|e| e.into_inner()).heartbeat(Duration::ZERO));
    let mut last_announce: Option<Instant> = None;
    let mut announce_to: Option<SocketAddr> = None;
    let mut buf = [0u8; 2048];
    loop {
        let now = Instant::now();
        // 1.1.3B52: on the list (its address looked up again each time, in case it changes).
        // (1.1.3B58: OdzAdmin can take it off the list and put it back.)
        let (announcement, private_now) = {
            let s = server.lock().unwrap_or_else(|e| e.into_inner());
            (s.announcement(), s.private)
        };
        if let Some(host) = &list_host
            && !private_now
            && last_announce.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(proto::ANNOUNCE_SECS))
        {
            last_announce = Some(now);
            let found = host.to_socket_addrs().ok().and_then(|mut all| all.find(SocketAddr::is_ipv4));
            if found.is_none() && announce_to.is_some() {
                say(&format!("The server list ({host}) can't be found just now"));
            }
            announce_to = found;
            if let Some(at) = announce_to {
                let _ = socket.send_to(&announcement.encode(), at);
            }
        }
        let mut out = Vec::new();
        if let Ok((n, from)) = socket.recv_from(&mut buf) {
            admin::BYTES_IN.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
            if let Some(msg) = Msg::decode(&buf[..n]) {
                out.extend(server.lock().unwrap_or_else(|e| e.into_inner()).handle(from, msg, now));
            }
        }
        out.extend(server.lock().unwrap_or_else(|e| e.into_inner()).sweep(Instant::now()));
        // 1.1.3B61: the scripts' commands done, and the events since given to them.
        if scripts.any() {
            scripts.tick(Instant::now(), &name);
            let said = scripts.take();
            let events: Vec<(Option<String>, String)> = {
                let mut s = server.lock().unwrap_or_else(|e| e.into_inner());
                for (script, line) in said {
                    out.extend(s.script_do(&script, &line));
                }
                s.script_out.drain(..).collect()
            };
            for (to, line) in events {
                scripts.send(to.as_deref(), &line);
            }
        }
        for (to, m) in out {
            let bytes = m.encode();
            admin::BYTES_OUT.fetch_add(bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);
            let _ = socket.send_to(&bytes, to);
        }
        if last_beat.elapsed() >= Duration::from_secs(30) {
            last_beat = Instant::now();
            say(&server.lock().unwrap_or_else(|e| e.into_inner()).heartbeat(started.elapsed()));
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

    fn hello(name: &str) -> Msg {
        Msg::Hello { name: name.into(), game: 0, key: [0; 16], password: String::new() }
    }

    fn server(now: Instant) -> Server {
        Server::new("Test server", 7788, now)
    }

    #[test]
    fn manually_added_ipv6_server_answers_discovery_and_join() {
        use std::net::{Ipv6Addr, SocketAddrV6};
        assert_eq!(proto::endpoint("::1"), "[::1]:7788");
        assert_eq!(proto::endpoint("[::1]"), "[::1]:7788");
        let listener = UdpSocket::bind((Ipv6Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        listener.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let peer = std::thread::spawn(move || {
            let mut server = server(Instant::now());
            let mut buf = [0u8; 2048];
            for _ in 0..2 {
                let (n, from) = listener.recv_from(&mut buf).unwrap();
                let req = Msg::decode(&buf[..n]).unwrap();
                for (to, reply) in server.handle(from, req, Instant::now()) {
                    listener.send_to(&reply.encode(), to).unwrap();
                }
            }
        });
        let found = mp_find::find(&mp_find::Search { list_host: None, lan_port: None,
            extra: vec![addr.to_string()], wait: Duration::from_millis(200) });
        assert!(found.iter().any(|f| f.address == addr.to_string() && f.lan));
        let client = UdpSocket::bind(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0)).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        client.send_to(&hello("IPv6 player").encode(), addr).unwrap();
        let mut buf = [0u8; 2048];
        let (n, _) = client.recv_from(&mut buf).unwrap();
        assert!(matches!(Msg::decode(&buf[..n]), Some(Msg::Welcome { .. })));
        peer.join().unwrap();
    }

    #[test]
    fn street_race_uses_shared_waypoint_and_only_an_entered_driver_can_win() {
        let now = Instant::now();
        let mut s = server(now);
        for n in 1..=3 { s.handle(addr(n), hello(&format!("Driver{n}")), now); }
        let command = |n, args: &str| Msg::Event(Event { n, from: 0, what: What::Chat(format!("/race {args}")) });
        let position = |seq, x, seat| Msg::State(State { seq, x, vehicle: 1, seat, ..State::default() });
        s.handle(addr(1), command(1, "create"), now);
        assert!(s.race.is_none());
        s.handle(addr(1), Msg::Event(Event { n: 2, from: 0, what: What::Ping { kind: proto::PING_WAYPOINT, x: 500.0, y: 0.0, z: 0.0 } }), now);
        s.handle(addr(1), command(3, "create"), now);
        s.handle(addr(2), command(1, "join"), now);
        s.handle(addr(1), position(1, 0.0, -1), now);
        s.handle(addr(2), position(1, 5.0, -1), now);
        assert!(!s.handle(addr(2), command(2, "start"), now).iter().any(|(_, m)| matches!(m, Msg::Relay(Event { what: What::Ping { .. }, .. }))));
        let start = s.handle(addr(1), command(4, "start"), now);
        assert_eq!(start.iter().filter(|(_, m)| matches!(m, Msg::Relay(Event { what: What::Ping { .. }, .. }))).count(), 2);
        assert!(s.handle(addr(1), command(4, "start"), now).is_empty());
        s.handle(addr(3), position(1, 500.0, -1), now);
        s.handle(addr(2), position(2, 500.0, 0), now);
        assert!(s.race.is_some());
        let won = s.handle(addr(2), position(3, 490.0, -1), now);
        assert!(won.iter().any(|(_, m)| matches!(m, Msg::Relay(Event { what: What::Chat(t), .. }) if t.contains("Driver2 won"))));
        assert!(s.race.is_none());
        s.handle(addr(1), command(5, "create"), now);
        s.handle(addr(1), Msg::Bye, now);
        assert!(s.race.is_none());
    }

    #[test]
    fn players_join_and_see_each_other() {
        let t0 = Instant::now();
        let mut s = server(t0);
        let out = s.handle(addr(1), hello("Ann"), t0);
        assert!(matches!(out[0], (a, Msg::Welcome { id: 1, players: 1 }) if a == addr(1)));
        let out = s.handle(addr(2), hello("Bo"), t0);
        assert!(matches!(out[0], (_, Msg::Welcome { id: 2, players: 2 })));
        // Both get the roster.
        assert_eq!(out.iter().filter(|(_, m)| matches!(m, Msg::Roster(r) if r.len() == 2)).count(), 2);
        s.handle(addr(3), hello("Cy"), t0);
        // Ann's state goes to everyone else, with Ann's number.
        let out = s.handle(addr(1), Msg::State(State { seq: 1, x: 5.0, id: 99, ..State::default() }), t0);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|(a, m)| *a != addr(1) && matches!(m, Msg::Other(st) if st.id == 1 && st.x == 5.0)));
        // A late one is dropped.
        assert!(s.handle(addr(1), Msg::State(State { seq: 1, ..State::default() }), t0).is_empty());
        // Ping answered; strangers' states refused.
        assert_eq!(s.handle(addr(1), Msg::Ping(7), t0), vec![(addr(1), Msg::Pong(7))]);
        assert!(matches!(s.handle(addr(9), Msg::State(State::default()), t0)[0].1, Msg::Refused { .. }));
    }

    #[test]
    fn odzadmin_bans_whitelist_limit_motd_kicks_and_pings() {
        let t0 = Instant::now();
        let mut s = server(t0);
        let refused = |out: &Vec<(SocketAddr, Msg)>| out.iter().find_map(|(_, m)| if let Msg::Refused { reason } = m { Some(reason.clone()) } else { None });
        // Banned by name (any address), until a time: refused with the reason.
        s.add_ban("Cheater", "", "", "aimbot", "boss", admin::unix_now() + 3600);
        let why = refused(&s.handle(addr(1), hello("cheater"), t0)).unwrap();
        assert!(why.starts_with("Banned until ") && why.ends_with(": aimbot"), "{why}");
        // By address, for ever.
        s.add_ban("", "10.0.0.1", "", "griefing", "boss", 0);
        assert_eq!(refused(&s.handle(addr(2), hello("Someone"), t0)).as_deref(), Some("Banned: griefing"));
        s.bans.clear();
        // The whitelist, then a limit of one.
        s.settings.whitelist_on = true;
        s.settings.whitelist = vec!["Ann".into()];
        assert!(refused(&s.handle(addr(3), hello("Bo"), t0)).unwrap().contains("whitelisted"));
        s.settings.motd = "Welcome to the test".into();
        let out = s.handle(addr(4), hello("ann"), t0);
        assert!(refused(&out).is_none());
        // The message of the day goes to them, three times, from the server (player 0).
        let motd = out.iter().filter(|(a, m)| *a == addr(4) && matches!(m, Msg::Relay(e) if e.from == 0 && e.what == What::Chat("Welcome to the test".into()))).count();
        assert_eq!(motd, 3);
        s.settings.whitelist_on = false;
        s.settings.max_players = 1;
        assert!(refused(&s.handle(addr(5), hello("Cy"), t0)).unwrap().contains("full (1 players)"));
        // Pinged every 5 s; the answer gives their delay.
        let pings: Vec<u64> = s.sweep(t0 + Duration::from_secs(6)).iter().filter_map(|(a, m)| if let (true, Msg::Ping(t)) = (*a == addr(4), m) { Some(*t) } else { None }).collect();
        assert_eq!(pings.len(), 1);
        s.handle(addr(4), Msg::Pong(pings[0]), t0 + Duration::from_millis(6045));
        assert_eq!(s.players[&addr(4)].ping_ms, Some(45));
        // Kicked: told why, three times, and gone.
        let out = s.kick(addr(4), "Kicked: be nice");
        assert_eq!(out.iter().filter(|(a, m)| *a == addr(4) && matches!(m, Msg::Refused { reason } if reason == "Kicked: be nice")).count(), 3);
        assert!(s.players.is_empty());
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(date(1_796_563_500), "2026-12-06 13:25 UTC");
    }

    fn hello_with(name: &str, key: u8, password: &str) -> Msg {
        Msg::Hello { name: name.into(), game: 0, key: [key; 16], password: password.into() }
    }

    fn refused(out: &[(SocketAddr, Msg)]) -> Option<String> {
        out.iter().find_map(|(_, m)| if let Msg::Refused { reason } = m { Some(reason.clone()) } else { None })
    }

    #[test]
    fn licenses_passwords_and_the_line_for_a_full_server() {
        let t0 = Instant::now();
        let mut s = server(t0);
        // A ban by license holds whatever name they use.
        let lic = license_of(&[5; 16]);
        assert!(lic.starts_with("license:") && lic.len() == 28 && license_of(&[0; 16]).is_empty());
        s.add_ban("", "", &lic, "cheating", "boss", 0);
        assert_eq!(refused(&s.handle(addr(1), hello_with("New Name", 5, ""), t0)).as_deref(), Some("Banned: cheating"));
        s.bans.clear();
        // The password.
        s.settings.password = "letmein".into();
        assert!(refused(&s.handle(addr(1), hello_with("Ann", 1, ""), t0)).unwrap().starts_with("Password needed"));
        assert!(refused(&s.handle(addr(1), hello_with("Ann", 1, "nope"), t0)).unwrap().starts_with("Password wrong"));
        assert!(refused(&s.handle(addr(1), hello_with("Ann", 1, "letmein"), t0)).is_none());
        assert!(matches!(s.handle(addr(9), Msg::InfoQuery(1), t0)[0].1, Msg::Info { locked: true, .. }));
        s.settings.password.clear();
        // Full at one: two wait in line, in turn; the first in line gets the free place, not the second.
        s.settings.max_players = 1;
        assert!(refused(&s.handle(addr(2), hello_with("Bo", 2, ""), t0)).unwrap().contains("1 of 1 in line"));
        assert!(refused(&s.handle(addr(3), hello_with("Cy", 3, ""), t0)).unwrap().contains("2 of 2 in line"));
        s.handle(addr(1), Msg::Bye, t0);
        assert!(refused(&s.handle(addr(3), hello_with("Cy", 3, ""), t0)).unwrap().contains("2 of 2 in line"));
        assert!(refused(&s.handle(addr(2), hello_with("Bo", 2, ""), t0)).is_none());
        // The player list keeps who came, by license.
        assert_eq!(s.known.len(), 2);
        assert_eq!(s.known[&license_of(&[2; 16])].name, "Bo");
        // One who stops asking leaves the line.
        s.handle(addr(2), Msg::Bye, t0);
        assert!(refused(&s.handle(addr(4), hello_with("Di", 4, ""), t0 + Duration::from_secs(20))).is_none());
    }

    #[test]
    fn rules_warn_then_kick_and_teleports_are_flagged() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.handle(addr(1), hello_with("Ann", 1, ""), t0);
        s.settings.no_god = true;
        let god = |seq: u32, x: f32| Msg::State(State { seq, x, moves: proto::MOVE_GOD, ..State::default() });
        let out = s.handle(addr(1), god(1, 0.0), t0);
        assert!(out.iter().any(|(a, m)| *a == addr(1) && matches!(m, Msg::Relay(e) if matches!(&e.what, What::Chat(t) if t.starts_with("WARNING: God mode")))));
        assert!(s.players.contains_key(&addr(1)));
        assert!(s.handle(addr(1), god(2, 0.0), t0 + Duration::from_secs(10)).iter().all(|(_, m)| !matches!(m, Msg::Refused { .. })));
        // Turned off and on again: warned afresh, not kicked.
        s.handle(addr(1), Msg::State(State { seq: 3, ..State::default() }), t0 + Duration::from_secs(20));
        s.handle(addr(1), god(4, 0.0), t0 + Duration::from_secs(21));
        assert!(s.players.contains_key(&addr(1)));
        let out = s.handle(addr(1), god(5, 0.0), t0 + Duration::from_secs(52));
        assert_eq!(refused(&out).as_deref(), Some("Kicked: God mode isn't allowed on this server"));
        assert!(!s.players.contains_key(&addr(1)));
        // A jump of 2 km in a moment: an alert.
        s.handle(addr(2), hello_with("Bo", 2, ""), t0);
        s.handle(addr(2), Msg::State(State { seq: 1, ..State::default() }), t0);
        s.handle(addr(2), Msg::State(State { seq: 2, x: 2000.0, ..State::default() }), t0 + Duration::from_millis(100));
        assert!(s.alerts.iter().any(|(_, t)| t.contains("Bo moved 2000 m")));
    }

    #[test]
    fn restarts_count_down_and_timed_messages_take_turns() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.handle(addr(1), hello_with("Ann", 1, ""), t0);
        let said = |out: &[(SocketAddr, Msg)]| -> Vec<String> {
            let mut all: Vec<String> = out.iter().filter_map(|(_, m)| if let Msg::Relay(Event { what: What::Chat(t), .. }) = m { Some(t.clone()) } else { None }).collect();
            all.dedup();
            all
        };
        // A restart at a set time: 15 minutes before, the countdown starts; at the time, everyone rejoins.
        let base = 1_800_000_000 - 1_800_000_000 % 86_400;
        s.settings.restarts = vec![(6, 0)];
        let six = base + 6 * 3600;
        assert!(said(&s.restarts(six - 3600)).is_empty());
        assert_eq!(said(&s.restarts(six - 900)), vec!["The server restarts in 15 minutes"]);
        assert!(said(&s.restarts(six - 899)).is_empty());
        assert_eq!(said(&s.restarts(six - 60)), vec!["The server restarts in 1 minute"]);
        let out = s.restarts(six);
        assert_eq!(refused(&out).as_deref(), Some("Server restarting: joining again in a moment"));
        assert!(s.players.is_empty() && s.restart_at.is_none());
        // Timed messages, in turn.
        s.handle(addr(1), hello_with("Ann", 1, ""), t0);
        s.settings.messages = vec!["One".into(), "Two".into()];
        s.settings.message_every = 1;
        s.handle(addr(1), Msg::Ping(1), t0 + Duration::from_secs(60));
        assert!(said(&s.sweep(t0 + Duration::from_secs(61))).contains(&"One".to_string()));
        s.handle(addr(1), Msg::Ping(2), t0 + Duration::from_secs(120));
        assert!(said(&s.sweep(t0 + Duration::from_secs(122))).contains(&"Two".to_string()));
    }

    #[test]
    fn world_things_go_to_the_players_near_their_owner() {
        let t0 = Instant::now();
        let mut s = server(t0);
        for (n, x) in [(1u16, 0.0f32), (2, 100.0), (3, 5000.0)] {
            s.handle(addr(n), hello_with(&format!("P{n}"), n as u8, ""), t0);
            s.handle(addr(n), Msg::State(State { seq: 1, x, ..State::default() }), t0);
        }
        let things = vec![proto::WorldThing { id: 4, kind: proto::WORLD_PERSON, ..Default::default() }];
        let out = s.handle(addr(1), Msg::World { from: 0, things: things.clone() }, t0);
        assert_eq!(out, vec![(addr(2), Msg::World { from: 1, things })]);
    }

    #[test]
    fn far_players_are_sent_twice_a_second_and_near_ones_every_time() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.handle(addr(1), hello("Near"), t0);
        s.handle(addr(2), hello("Far"), t0);
        s.handle(addr(3), hello("Mover"), t0);
        s.handle(addr(1), Msg::State(State { seq: 1, ..State::default() }), t0);
        s.handle(addr(2), Msg::State(State { seq: 1, x: 5000.0, ..State::default() }), t0);
        let sent_to = |out: &Vec<(SocketAddr, Msg)>| out.iter().filter(|(_, m)| matches!(m, Msg::Other(_))).map(|(a, _)| *a).collect::<Vec<_>>();
        let st = |seq: u32| Msg::State(State { seq, x: 10.0, ..State::default() });
        // The first goes to both; the next 100 ms later only to the near one; after half a second, both again.
        let mut first = sent_to(&s.handle(addr(3), st(1), t0));
        first.sort();
        assert_eq!(first, vec![addr(1), addr(2)]);
        assert_eq!(sent_to(&s.handle(addr(3), st(2), t0 + Duration::from_millis(100))), vec![addr(1)]);
        let mut later = sent_to(&s.handle(addr(3), st(3), t0 + Duration::from_millis(600)));
        later.sort();
        assert_eq!(later, vec![addr(1), addr(2)]);
    }

    #[test]
    fn the_later_of_two_in_one_seat_is_told_to_move() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.handle(addr(1), hello("First"), t0);
        s.handle(addr(2), hello("Second"), t0);
        let driving = |seq: u32, x: f32| Msg::State(State { seq, x, vehicle: 77, seat: -1, ..State::default() });
        let told = |out: &Vec<(SocketAddr, Msg)>| out.iter().find_map(|(a, m)| matches!(m, Msg::SeatTaken { .. }).then_some(*a));
        assert_eq!(told(&s.handle(addr(1), driving(1, 0.0), t0)), None);
        // Another vehicle of the model alongside: not the same one.
        assert_eq!(told(&s.handle(addr(2), driving(1, 3.0), t0 + Duration::from_secs(1))), None);
        // In the same one: the later is told (and not again for 2 s); the first never is.
        let out = s.handle(addr(2), driving(2, 0.5), t0 + Duration::from_secs(2));
        assert_eq!(told(&out), Some(addr(2)));
        assert!(out.iter().any(|(_, m)| matches!(m, Msg::SeatTaken { by: 1 })));
        assert_eq!(told(&s.handle(addr(2), driving(3, 0.5), t0 + Duration::from_millis(2500))), None);
        assert_eq!(told(&s.handle(addr(1), driving(2, 0.0), t0 + Duration::from_secs(3))), None);
        assert_eq!(told(&s.handle(addr(2), driving(4, 0.5), t0 + Duration::from_secs(5))), Some(addr(2)));
    }

    #[test]
    fn scripts_hear_joins_chat_and_their_commands_and_act_on_players() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.scripting = true;
        s.handle(addr(1), hello_with("Ann", 1, ""), t0);
        s.handle(addr(2), hello("Bo"), t0);
        let events: Vec<(Option<String>, String)> = s.script_out.drain(..).collect();
        assert_eq!(events.len(), 2);
        assert!(events[0].0.is_none() && events[0].1.starts_with("{\"event\":\"join\",\"id\":1,\"name\":\"Ann\",\"license\":\"license:"));
        assert_eq!(events[1].1, "{\"event\":\"join\",\"id\":2,\"name\":\"Bo\",\"license\":\"\"}");
        // A command taken by a script: to it alone, and not to the other players.
        assert!(s.script_do("cmds.ps1", "{\"do\":\"command\",\"name\":\"/Heal\"}").is_empty());
        let chat = |n: u32, text: &str| Msg::Event(Event { from: 0, n, what: What::Chat(text.into()) });
        assert!(s.handle(addr(2), chat(1, "/heal me now"), t0).is_empty());
        assert!(s.handle(addr(2), chat(1, "/heal me now"), t0).is_empty());
        assert_eq!(
            s.script_out.drain(..).collect::<Vec<_>>(),
            vec![(Some("cmds.ps1".to_string()), "{\"event\":\"command\",\"id\":2,\"name\":\"Bo\",\"license\":\"\",\"command\":\"heal\",\"args\":\"me now\"}".to_string())]
        );
        // Other chat (and commands no script took) go on as before, and to the scripts once.
        assert_eq!(s.handle(addr(2), chat(2, "/dance"), t0).len(), 1);
        assert_eq!(s.handle(addr(2), chat(3, "hi \"all\""), t0).len(), 1);
        assert_eq!(s.handle(addr(2), chat(3, "hi \"all\""), t0).len(), 1);
        let lines: Vec<String> = s.script_out.drain(..).map(|(_, l)| l).collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with("\"text\":\"hi \\\"all\\\"\"}"), "{}", lines[1]);
        // The scripts' commands.
        let said = s.script_do("a.py", "{\"do\":\"say\",\"text\":\"Welcome\"}");
        assert_eq!(said.len(), 6);
        assert!(said.iter().all(|(_, m)| matches!(m, Msg::Relay(Event { from: 0, what: What::Chat(t), .. }) if t == "Welcome")));
        let told = s.script_do("a.py", "{\"do\":\"tell\",\"id\":2,\"text\":\"Psst\"}");
        assert!(told.len() == 3 && told.iter().all(|(a, _)| *a == addr(2)));
        let healed = s.script_do("a.py", "{\"do\":\"heal\",\"id\":1}");
        assert!(healed.len() == 3 && healed.iter().all(|(a, m)| *a == addr(1) && matches!(m, Msg::Admin { kind: proto::ADMIN_HEAL, .. })));
        let moved = s.script_do("a.py", "{\"do\":\"teleport\",\"id\":1,\"x\":10,\"y\":20,\"z\":30}");
        assert!(matches!(moved[0].1, Msg::Admin { kind: proto::ADMIN_TELEPORT, x: 10.0, y: 20.0, z: 30.0 }));
        assert!(s.script_do("a.py", "{\"do\":\"heal\",\"id\":9}").is_empty());
        assert!(s.script_do("a.py", "just a line").is_empty());
        assert!(s.script_do("a.py", "{\"do\":\"players\"}").is_empty());
        let players = s.script_out.pop_back().unwrap();
        assert_eq!(players.0.as_deref(), Some("a.py"));
        assert!(players.1.starts_with("{\"event\":\"players\",\"players\":[{\"id\":1,\"name\":\"Ann\"") && players.1.contains("\"id\":2"));
        // Kicked and banned by a script: in the history as the script, the leave told to the scripts.
        let kicked = s.script_do("a.py", "{\"do\":\"ban\",\"id\":2,\"hours\":1,\"reason\":\"Spam\"}");
        assert!(matches!(&kicked[0].1, Msg::Refused { reason } if reason.contains("Spam")));
        assert!(!s.players.contains_key(&addr(2)) && s.bans.len() == 1 && s.bans[0].by == "script a.py");
        assert!(s.history.back().is_some_and(|h| h.admin == "script a.py" && h.what == "Banned"));
        assert!(s.script_out.back().is_some_and(|(_, l)| l.starts_with("{\"event\":\"leave\",\"id\":2")));
        // No scripts: nothing kept for them.
        let mut quiet = server(t0);
        quiet.handle(addr(1), hello("Ann"), t0);
        assert!(quiet.script_out.is_empty());
    }

    #[test]
    fn voices_go_to_the_players_near_enough_to_hear() {
        let t0 = Instant::now();
        let mut s = server(t0);
        for (n, x) in [(1, 0.0), (2, 30.0), (3, 500.0)] {
            s.handle(addr(n), hello(&format!("P{n}")), t0);
            let st = State { x, ..State::default() };
            s.handle(addr(n), Msg::State(State { seq: 1, ..st }), t0);
        }
        let voice = |seq: u16| Msg::Voice { from: 0, seq, data: vec![1, 2, 3] };
        let out = s.handle(addr(1), voice(1), t0);
        assert_eq!(out.len(), 1);
        assert!(matches!(&out[0], (a, Msg::Voice { from: 1, seq: 1, data }) if *a == addr(2) && data == &[1, 2, 3]));
        // No more than 30 a second.
        let sent: usize = (2..40).map(|n| s.handle(addr(1), voice(n), t0).len()).sum();
        assert_eq!(sent, 29);
        assert_eq!(s.handle(addr(1), voice(41), t0 + Duration::from_millis(1100)).len(), 1);
        assert!(s.handle(addr(9), voice(1), t0).is_empty());
    }

    #[test]
    fn chat_and_spawns_go_to_everyone_else_from_the_sender() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.handle(addr(1), hello("Ann"), t0);
        s.handle(addr(2), hello("Bo"), t0);
        let chat = Msg::Event(Event { from: 77, n: 5, what: What::Chat("hi".into()) });
        let out = s.handle(addr(1), chat.clone(), t0);
        assert_eq!(out.len(), 1);
        assert!(matches!(&out[0], (a, Msg::Relay(Event { from: 1, n: 5, what: What::Chat(t) })) if *a == addr(2) && t == "hi"));
        // The same event again (a copy) still goes on; the trainers use it once.
        assert_eq!(s.handle(addr(1), chat, t0).len(), 1);
        assert!(matches!(s.handle(addr(9), Msg::Event(Event { from: 0, n: 1, what: What::Unspawn }), t0)[0].1, Msg::Refused { .. }));
    }

    #[test]
    fn the_heartbeat_counts_players_and_time_up() {
        let t0 = Instant::now();
        let mut s = server(t0);
        assert_eq!(s.heartbeat(Duration::ZERO), "Running: 0 of 32 players (up 0h 00m)");
        s.handle(addr(1), hello("A"), t0);
        assert_eq!(s.heartbeat(Duration::from_secs(3_900)), "Running: 1 of 32 players (up 1h 05m)");
        assert!(clock().ends_with(" UTC") && clock().len() == 12);
    }

    #[test]
    fn a_full_server_and_nameless_players_are_refused() {
        let t0 = Instant::now();
        let mut s = server(t0);
        for n in 0..MAX_PLAYERS as u16 {
            assert!(matches!(s.handle(addr(n), hello("P"), t0)[0].1, Msg::Welcome { .. }));
        }
        assert!(matches!(&s.handle(addr(100), hello("P"), t0)[0].1, Msg::Refused { reason } if reason.contains("full")));
        let mut s = server(t0);
        assert!(matches!(s.handle(addr(102), hello(""), t0)[0].1, Msg::Refused { .. }));
    }

    #[test]
    fn quiet_players_time_out_and_leavers_leave() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.handle(addr(1), hello("A"), t0);
        s.handle(addr(2), hello("B"), t0);
        let out = s.handle(addr(2), Msg::Bye, t0);
        assert!(matches!(&out[0], (a, Msg::Roster(r)) if *a == addr(1) && r.len() == 1));
        let later = t0 + Duration::from_secs(TIMEOUT_SECS + 1);
        s.sweep(later);
        assert!(s.players.is_empty());
    }

    #[test]
    fn servers_answer_who_they_are_and_the_list_host_lists_them() {
        let t0 = Instant::now();
        let mut s = server(t0);
        s.handle(addr(1), hello("Ann"), t0);
        assert_eq!(s.handle(addr(5), Msg::InfoQuery(3), t0), vec![(addr(5), Msg::Info { t: 3, name: "Test server".into(), players: 1, max: 32, locked: false })]);
        // Two servers announce; one again (counted once), with its port, not the one it sent from.
        let other = SocketAddr::from(([203, 0, 113, 7], 50_000));
        let announce = |players| Msg::Announce { name: "Bo's".into(), port: 7790, players, max: 32 };
        assert!(s.handle(other, announce(2), t0).is_empty());
        s.handle(other, announce(5), t0);
        s.handle(SocketAddr::from(([198, 51, 100, 1], 7788)), Msg::Announce { name: String::new(), port: 7788, players: 0, max: 32 }, t0);
        let out = s.handle(addr(6), Msg::ListQuery(8), t0);
        assert_eq!(out.len(), 1);
        let Msg::List { t: 8, servers } = &out[0].1 else { panic!("{out:?}") };
        assert_eq!(servers.len(), 3);
        assert_eq!(servers[0], Listed { ip: [0; 4], port: 7788, name: "Test server".into(), players: 1, max: 32 });
        assert_eq!(servers[1], Listed { ip: [203, 0, 113, 7], port: 7790, name: "Bo's".into(), players: 5, max: 32 });
        assert_eq!(servers[2].name, "OdysseyVI server");
        // Quiet servers drop off the list.
        let later = t0 + Duration::from_secs(proto::LISTED_SECS + 1);
        let Msg::List { servers, .. } = &s.handle(addr(6), Msg::ListQuery(9), later)[0].1 else { panic!() };
        assert_eq!(servers.len(), 1);
    }

    #[test]
    fn a_long_list_comes_in_datagrams_of_sixteen() {
        let t0 = Instant::now();
        let mut s = server(t0);
        for n in 0..40u8 {
            s.handle(SocketAddr::from(([10, 1, 0, n], 7788)), Msg::Announce { name: format!("S{n}"), port: 7788, players: 0, max: 32 }, t0);
        }
        let out = s.handle(addr(6), Msg::ListQuery(1), t0);
        assert_eq!(out.iter().map(|(_, m)| if let Msg::List { servers, .. } = m { servers.len() } else { 0 }).collect::<Vec<_>>(), vec![16, 16, 9]);
        for (_, m) in &out {
            assert!(m.encode().len() <= proto::MAX_DATAGRAM);
        }
    }

    #[test]
    fn the_launcher_finds_the_list_host_and_the_servers_it_lists() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        let at = socket.local_addr().unwrap();
        let mut s = Server::new("List host", at.port(), Instant::now());
        // A server somewhere that told the list it's there, but won't answer (a test address).
        s.handle(SocketAddr::from(([192, 0, 2, 9], 7788)), Msg::Announce { name: "Far away".into(), port: 7790, players: 4, max: 32 }, Instant::now());
        s.handle(addr(1), hello("Ann"), Instant::now());
        let running = std::thread::spawn(move || {
            let until = Instant::now() + Duration::from_millis(1200);
            let mut buf = [0u8; 2048];
            while Instant::now() < until {
                if let Ok((n, from)) = socket.recv_from(&mut buf)
                    && let Some(m) = Msg::decode(&buf[..n])
                {
                    for (to, out) in s.handle(from, m, Instant::now()) {
                        let _ = socket.send_to(&out.encode(), to);
                    }
                }
            }
        });
        let search = mp_find::Search { list_host: Some(at.to_string()), lan_port: None, extra: Vec::new(), wait: Duration::from_millis(800) };
        let found = mp_find::find(&search);
        running.join().unwrap();
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!((found[0].name.as_str(), found[0].address.clone(), found[0].players, found[0].lan), ("List host", at.to_string(), 1, true));
        assert!(found[0].ping_ms.is_some());
        assert_eq!((found[1].name.as_str(), found[1].address.as_str(), found[1].players, found[1].ping_ms), ("Far away", "192.0.2.9:7790", 4, None));
        assert!(!found[1].lan);
        assert_eq!(mp_find::resolve("127.0.0.1").map(|a| a.port()), Some(proto::PORT));
        assert_eq!(mp_find::resolve(" 127.0.0.1:7800 ").map(|a| a.port()), Some(7800));
        assert_eq!(mp_find::resolve(""), None);
    }

    #[test]
    fn two_trainers_talk_through_a_real_socket() {
        let server_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        server_socket.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        let at = server_socket.local_addr().unwrap();
        let a = UdpSocket::bind("127.0.0.1:0").unwrap();
        let b = UdpSocket::bind("127.0.0.1:0").unwrap();
        for s in [&a, &b] {
            s.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        }
        let mut s = server(Instant::now());
        let pump = |s: &mut Server| {
            let mut buf = [0u8; 2048];
            let (n, from) = server_socket.recv_from(&mut buf).unwrap();
            for (to, m) in s.handle(from, Msg::decode(&buf[..n]).unwrap(), Instant::now()) {
                server_socket.send_to(&m.encode(), to).unwrap();
            }
        };
        a.send_to(&hello("A").encode(), at).unwrap();
        pump(&mut s);
        b.send_to(&hello("B").encode(), at).unwrap();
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
