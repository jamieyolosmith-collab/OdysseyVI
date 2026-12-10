//! OdysseyVI 1.1.3B52: finding multiplayer servers, for the launcher's server list.
//!
//! Asks the list host ([`proto::LIST_HOST`]) for every server it knows, asks the home network (a
//! broadcast) and any addresses the player added, then asks each server found about itself: its name, how
//! many are playing, and (from how long the answer takes) the delay. Standard library only; it sits beside
//! the messages (`mp_proto.rs`, included as `proto` beside this module) and is included by the launcher, and
//! by the server for its tests.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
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
    let with_port = proto::endpoint(t);
    with_port.to_socket_addrs().ok()?.find_map(|a| match a {
        SocketAddr::V4(v4) => Some(v4),
        SocketAddr::V6(_) => None,
    })
}

/// Looks for servers as `search` says; the ones that answered first (nearest first), then the ones listed
/// that didn't.
pub fn find(search: &Search) -> Vec<Found> {
    let mut extra4 = Vec::new();
    let mut extra6 = Vec::new();
    for text in &search.extra {
        if text.trim().is_empty() { continue; }
        for addr in proto::endpoint(text).to_socket_addrs().into_iter().flatten() {
            if addr.is_ipv6() { extra6.push(addr); } else { extra4.push(addr); }
        }
    }
    let mut out = std::thread::scope(|scope| {
        let ipv6 = (!extra6.is_empty()).then(|| scope.spawn(|| find_on(search, &extra6, true)));
        let mut found = find_on(search, &extra4, false);
        if let Some(worker) = ipv6 { found.extend(worker.join().unwrap_or_default()); }
        found
    });
    sort_found(&mut out);
    out
}

fn local_address(addr: SocketAddr) -> bool {
    match addr.ip() {
        IpAddr::V4(ip) => is_lan(ip),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

fn find_on(search: &Search, extra: &[SocketAddr], ipv6: bool) -> Vec<Found> {
    let bind = if ipv6 { "[::]:0" } else { "0.0.0.0:0" };
    let Ok(socket) = UdpSocket::bind(bind) else { return Vec::new() };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(30)));
    let _ = socket.set_broadcast(true);
    let start = Instant::now();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
    // Each address asked, when; what the list said about each; what each answered.
    let mut asked: HashMap<SocketAddr, Instant> = HashMap::new();
    let mut listed: HashMap<SocketAddr, proto::Listed> = HashMap::new();
    let mut answered: HashMap<SocketAddr, (String, u8, u8, u32, bool)> = HashMap::new();
    let mut broadcast_at: Option<Instant> = None;
    let ask = |at: SocketAddr, asked: &mut HashMap<SocketAddr, Instant>| {
        if !asked.contains_key(&at) {
            asked.insert(at, Instant::now());
            let _ = socket.send_to(&Msg::InfoQuery(t).encode(), at);
        }
    };
    let host = if ipv6 { None } else { search.list_host.as_deref().and_then(resolve).map(SocketAddr::V4) };
    let send_list_query = || {
        if let Some(h) = host {
            let _ = socket.send_to(&Msg::ListQuery(t).encode(), h);
        }
    };
    send_list_query();
    if !ipv6 && let Some(port) = search.lan_port {
        broadcast_at = Some(Instant::now());
        let _ = socket.send_to(&Msg::InfoQuery(t).encode(), SocketAddrV4::new(Ipv4Addr::BROADCAST, port));
    }
    for &at in extra { ask(at, &mut asked); }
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
        match Msg::decode(&buf[..n]) {
            Some(Msg::List { t: got, servers }) if got == t && Some(from) == host => {
                let IpAddr::V4(sender) = from.ip() else { continue };
                for s in servers {
                    let ip = if s.ip == [0; 4] { sender } else { Ipv4Addr::from(s.ip) };
                    let at = SocketAddr::V4(SocketAddrV4::new(ip, s.port));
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
            lan: local_address(*at),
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
        out.push(Found { name: l.name.clone(), address: at.to_string(), players: l.players, max: l.max, ping_ms: None, lan: local_address(*at), locked: false });
    }
    out
}

fn sort_found(out: &mut [Found]) {
    out.sort_by(|a, b| match (a.ping_ms, b.ping_ms) {
        (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.name.cmp(&b.name)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.name.cmp(&b.name),
    });
}
