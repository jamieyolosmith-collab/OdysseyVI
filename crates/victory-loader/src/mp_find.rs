//! OdysseyVI 1.1.3B52: finding multiplayer servers, for the launcher's server list.
//!
//! Asks the list host ([`proto::LIST_HOST`]) for every server it knows, asks the home network (a
//! broadcast) and any addresses the player added, then asks each server found about itself: its name, how
//! many are playing, and (from how long the answer takes) the delay. Standard library only; it sits beside
//! the messages (`mp_proto.rs`, included as `proto` beside this module) and is included by the launcher, and
//! by the server for its tests.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use super::proto::{self, Msg};

/// A server found.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    /// "ip:port", as the launcher puts it in the server setting.
    pub address: String,
    pub players: u8,
    pub max: u8,
    /// The delay to it, when it answered.
    pub ping_ms: Option<u32>,
    /// On the home network.
    pub lan: bool,
    /// 1.1.3B59: it needs a password.
    pub locked: bool,
}

/// Where to look.
#[derive(Clone, Debug)]
pub struct Search {
    /// The list host ("host:port"), or None.
    pub list_host: Option<String>,
    /// The port a broadcast on the home network is sent to, or None for no broadcast.
    pub lan_port: Option<u16>,
    /// Addresses the player added ("host" or "host:port").
    pub extra: Vec<String>,
    /// How long to wait for answers in all.
    pub wait: Duration,
}

impl Default for Search {
    fn default() -> Self {
        Search { list_host: Some(proto::LIST_HOST.to_string()), lan_port: Some(proto::PORT), extra: Vec::new(), wait: Duration::from_millis(1500) }
    }
}

/// Whether an address is on a home network (or this PC).
pub fn is_lan(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_loopback() || ip.is_link_local()
}

/// "host" or "host:port" as an IPv4 address with its port (the default one if none is given).
pub fn resolve(text: &str) -> Option<SocketAddrV4> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let with_port = if t.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) { t.to_string() } else { format!("{t}:{}", proto::PORT) };
    with_port.to_socket_addrs().ok()?.find_map(|a| match a {
        SocketAddr::V4(v4) => Some(v4),
        SocketAddr::V6(_) => None,
    })
}

/// Looks for servers as `search` says; the ones that answered first (nearest first), then the ones listed
/// that didn't.
pub fn find(search: &Search) -> Vec<Found> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else { return Vec::new() };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(30)));
    let _ = socket.set_broadcast(true);
    let start = Instant::now();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
    // Each address asked, when; what the list said about each; what each answered.
    let mut asked: HashMap<SocketAddrV4, Instant> = HashMap::new();
    let mut listed: HashMap<SocketAddrV4, proto::Listed> = HashMap::new();
    let mut answered: HashMap<SocketAddrV4, (String, u8, u8, u32, bool)> = HashMap::new();
    let mut broadcast_at: Option<Instant> = None;
    let ask = |at: SocketAddrV4, asked: &mut HashMap<SocketAddrV4, Instant>| {
        if !asked.contains_key(&at) {
            asked.insert(at, Instant::now());
            let _ = socket.send_to(&Msg::InfoQuery(t).encode(), at);
        }
    };
    let host = search.list_host.as_deref().and_then(resolve);
    let send_list_query = || {
        if let Some(h) = host {
            let _ = socket.send_to(&Msg::ListQuery(t).encode(), h);
        }
    };
    send_list_query();
    if let Some(port) = search.lan_port {
        broadcast_at = Some(Instant::now());
        let _ = socket.send_to(&Msg::InfoQuery(t).encode(), SocketAddrV4::new(Ipv4Addr::BROADCAST, port));
    }
    for e in &search.extra {
        if let Some(at) = resolve(e) {
            ask(at, &mut asked);
        }
    }
    let mut list_again = true;
    let mut buf = [0u8; 2048];
    while start.elapsed() < search.wait {
        // The list asked for again once, in case the first was lost.
        if list_again && start.elapsed() >= search.wait / 4 {
            list_again = false;
            if listed.is_empty() {
                send_list_query();
            }
        }
        let Ok((n, from)) = socket.recv_from(&mut buf) else { continue };
        let SocketAddr::V4(from) = from else { continue };
        match Msg::decode(&buf[..n]) {
            Some(Msg::List { t: got, servers }) if got == t && Some(from) == host => {
                for s in servers {
                    let ip = if s.ip == [0; 4] { *from.ip() } else { Ipv4Addr::from(s.ip) };
                    let at = SocketAddrV4::new(ip, s.port);
                    listed.insert(at, s);
                    ask(at, &mut asked);
                }
            }
            Some(Msg::Info { t: got, name, players, max, locked }) if got == t => {
                let sent = asked.get(&from).copied().or(broadcast_at).unwrap_or(start);
                let ms = sent.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
                answered.entry(from).or_insert((name, players, max, ms, locked));
            }
            _ => {}
        }
    }
    let mut out: Vec<Found> = answered
        .iter()
        .map(|(at, (name, players, max, ms, locked))| Found {
            name: name.clone(),
            address: at.to_string(),
            players: *players,
            max: *max,
            ping_ms: Some(*ms),
            lan: is_lan(*at.ip()),
            locked: *locked,
        })
        .collect();
    for (at, l) in &listed {
        if answered.contains_key(at) {
            continue;
        }
        // A listed server that didn't answer at its internet address but did on the home network (a router
        // that can't loop back) is shown once.
        if out.iter().any(|f| f.lan && f.name == l.name && f.address.ends_with(&format!(":{}", at.port()))) {
            continue;
        }
        out.push(Found { name: l.name.clone(), address: at.to_string(), players: l.players, max: l.max, ping_ms: None, lan: is_lan(*at.ip()), locked: false });
    }
    out.sort_by(|a, b| match (a.ping_ms, b.ping_ms) {
        (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.name.cmp(&b.name)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.name.cmp(&b.name),
    });
    out
}
