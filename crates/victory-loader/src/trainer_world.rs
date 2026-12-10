//! OdysseyVI 1.1.3B60: the shared world, FiveM's OneSync in small.
//!
//! Each player's game sends the cars and people it made around them (traffic, pedestrians, parked cars,
//! police chasing them): every world thing within [`proto::WORLD_METRES`] that isn't a mission's, a player
//! or anything the trainer made. The others draw them: a copy of each, moved to match. Where players are
//! together, only one game makes traffic and pedestrians (the lowest player number within 300 m); the
//! others make none there and clear their own, so everyone sees the same street. A copy killed or wrecked
//! here is told to its owner, whose game kills or wrecks the real one, and so everyone's copy.
//!
//! A child of the multiplayer client (`trainer_net.rs`); the copies are made by jobs, like other players'.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::proto::{self, State, What, WorldThing};
use super::super::super::{Thing, V3, b, call, cells, f, i, is, log, position, v3, vehicle_of, with, yes};
use super::super::{JOBS, Job, exists, heading, id, load_model, make_person, model_done};

pub(super) mod cmd {
    pub const VEHICLE_DENSITY: u64 = 0x03D8_4ECC_9F9C_8B14; // (float), this frame
    pub const RANDOM_VEHICLE_DENSITY: u64 = 0x6F1E_15F3_E06E_2BBB; // (float), this frame
    pub const PARKED_DENSITY: u64 = 0xC729_E2B5_0120_5689; // (float), this frame
    pub const PED_DENSITY: u64 = 0x20E1_0293_D13A_DD21; // (float), this frame
    pub const SCENARIO_DENSITY: u64 = 0x5E3F_C767_85AA_9EBC; // (float), this frame
}

pub(crate) const IDS: [u64; 5] = [cmd::VEHICLE_DENSITY, cmd::RANDOM_VEHICLE_DENSITY, cmd::PARKED_DENSITY, cmd::PED_DENSITY, cmd::SCENARIO_DENSITY];

/// Within this of a lower-numbered player, this player's game makes no traffic or pedestrians (and makes
/// them again past the second distance).
const SHARE_WITHIN: f32 = 300.0;
const SHARE_UNTIL: f32 = 350.0;
/// How often this player's world things are looked for and sent.
const SCAN_EVERY: Duration = Duration::from_millis(400);
const SEND_EVERY: Duration = Duration::from_millis(200);
/// The most of this player's world things sent (cars and people each), and copies of others' drawn.
const MOST_SENT: usize = 20;
const MOST_COPIES: usize = 48;
/// Copies are drawn within this of this player, and go when their owner hasn't sent them for a while.
const DRAW_WITHIN: f32 = 200.0;
const COPY_STALE: Duration = Duration::from_millis(2000);

/// Whether this player's game makes traffic and pedestrians where they are.
static MAKER: AtomicBool = AtomicBool::new(true);
static STORY_ACTORS: AtomicBool = AtomicBool::new(false);
pub(crate) fn story_actors() -> bool { STORY_ACTORS.load(Ordering::Relaxed) }
pub(crate) fn toggle_story_actors() -> bool { !STORY_ACTORS.fetch_xor(true, Ordering::Relaxed) }

fn law_model(model: u64) -> bool {
    static MODELS: std::sync::OnceLock<HashSet<u64>> = std::sync::OnceLock::new();
    MODELS.get_or_init(|| super::super::super::super::people::PEOPLE.iter()
        .filter(|(_, _, category)| *category == "Police & Law")
        .map(|(model, _, _)| *model).collect()).contains(&model)
}

fn priority(t: &WorldThing) -> u8 {
    if t.flags & proto::WORLD_STORY != 0 { 0 } else if t.flags & proto::WORLD_LAW != 0 { 1 } else { 2 }
}

/// Others' world things as last sent: (owner, their number) -> (when, the thing).
static SEEN: Mutex<Option<HashMap<(u16, u16), (Instant, WorldThing)>>> = Mutex::new(None);

/// A copy of another's world thing (and, in a vehicle, its driver).
struct Copy {
    thing: Thing,
    driver: Thing,
    kind: u8,
    /// Told its owner it was killed or wrecked here.
    told: bool,
    last_health: Option<u8>,
    walking: bool,
    aim: V3,
    steered: Option<Instant>,
}

/// The copies, the ones waiting to be made (one job at a time), and this player's own world things.
struct World {
    copies: HashMap<(u16, u16), Copy>,
    making: VecDeque<(u16, u16)>,
    job_out: bool,
    /// This player's world things: their numbers, where each was (for its velocity), the last scan.
    numbers: HashMap<Thing, u16>,
    next: u16,
    was: HashMap<u16, (Instant, V3)>,
    mine: Vec<WorldThing>,
    handles: HashMap<u16, Thing>,
    scanned: Option<Instant>,
    sent: Option<Instant>,
    cleared: Option<Instant>,
    logged: Option<Instant>,
}

static WORLD: Mutex<Option<World>> = Mutex::new(None);

fn world() -> std::sync::MutexGuard<'static, Option<World>> {
    let mut w = WORLD.lock().unwrap_or_else(|e| e.into_inner());
    if w.is_none() {
        *w = Some(World {
            copies: HashMap::new(),
            making: VecDeque::new(),
            job_out: false,
            numbers: HashMap::new(),
            next: 1,
            was: HashMap::new(),
            mine: Vec::new(),
            handles: HashMap::new(),
            scanned: None,
            sent: None,
            cleared: None,
            logged: None,
        });
    }
    w
}

/// Others' world things, as they come (the network thread).
pub(super) fn receive(owner: u16, things: Vec<WorldThing>) {
    let now = Instant::now();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let all = seen.get_or_insert_with(HashMap::new);
    for t in things {
        if t.x.is_finite() && t.y.is_finite() && t.z.is_finite() {
            all.insert((owner, t.id), (now, t));
        }
    }
    all.retain(|_, (when, _)| now.duration_since(*when) < COPY_STALE);
}

/// Whether this player's game makes traffic and pedestrians where they are: unless a lower-numbered player
/// is within 300 m (until they're 350 m off).
pub(crate) fn maker(me: u16, others: &[(u16, f32)], was_maker: bool) -> bool {
    let limit = if was_maker { SHARE_WITHIN } else { SHARE_UNTIL };
    !others.iter().any(|(id, metres)| *id < me && *metres <= limit)
}

/// Whether a world thing of another's is drawn here: near enough, not this player's own, and not where a
/// copy of a player's own vehicle already is (the same model within 4 m).
pub(crate) fn draw_it(t: &WorldThing, me: V3, taken: &[(V3, u64)]) -> bool {
    let at = v3(t.x, t.y, t.z);
    let d = ((at.x - me.x).powi(2) + (at.y - me.y).powi(2) + (at.z - me.z).powi(2)).sqrt();
    d <= DRAW_WITHIN && !taken.iter().any(|(p, model)| *model == t.model && ((p.x - at.x).powi(2) + (p.y - at.y).powi(2) + (p.z - at.z).powi(2)).sqrt() < 4.0)
}

/// This player's world things: the cars and people around them the game made (not a mission's, a player's,
/// or the trainer's), cars with their driver, people on foot.
/// 1.1.3B64: `ours`: the trainer's own made things (other players and copies of their world), never sent;
/// other kept ("mission") things are sent while this player is wanted (the police after them can be).
fn scan(me: Thing, here: V3, include_kept: bool, ours: &[Thing]) -> (Vec<Thing>, Vec<Thing>) {
    let sendable = |t: Thing| !ours.contains(&t) && (include_kept || !yes(call(id::IS_MISSION_ENTITY, &with(t, &[]))));
    let mine = vehicle_of(me);
    let mut cars: Vec<Thing> = Vec::new();
    let mut people: Vec<Thing> = Vec::new();
    for ring in [0.0f32, 40.0, 90.0, 140.0] {
        for k in 0..if ring == 0.0 { 1 } else { 8 } {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let [p0, p1] = cells(v3(here.x + ring * a.cos(), here.y + ring * a.sin(), here.z));
            let reach = if ring == 0.0 { 30.0 } else { 35.0 };
            {
                let v = super::super::super::thing(call(id::CLOSEST_VEHICLE, &[p0, p1, f(reach), 0, i(70)]));
                if exists(v) && v != mine && !cars.contains(&v) && sendable(v) {
                    let driver = super::super::super::thing(call(id::IN_SEAT, &with(v, &[i(-1)])));
                    if !(exists(driver) && yes(call(id::IS_A_PLAYER, &with(driver, &[])))) {
                        cars.push(v);
                    }
                }
            }
            {
                let mut found: Thing = [0, 0];
                let ok = yes(call(id::CLOSEST_PERSON, &[p0, p1, f(reach), b(true), b(true), found.as_mut_ptr() as u64, 0, 0, 0, 0]));
                let person = with(found, &[]);
                if ok
                    && exists(found)
                    && found != me
                    && !people.contains(&found)
                    && yes(call(id::IS_A_PERSON, &person))
                    && !yes(call(id::IS_A_PLAYER, &person))
                    && sendable(found)
                    && !is(vehicle_of(found))
                {
                    people.push(found);
                }
            }
        }
    }
    let near = |t: &Thing| {
        let p = position(*t);
        ((p.x - here.x).powi(2) + (p.y - here.y).powi(2) + (p.z - here.z).powi(2)).sqrt() <= proto::WORLD_METRES
    };
    cars.retain(near);
    people.retain(near);
    (cars, people)
}

/// A world thing of this player's as it's sent.
fn describe(w: &mut World, t: Thing, kind: u8, now: Instant, publishing_story: bool) -> WorldThing {
    let n = match w.numbers.get(&t) {
        Some(n) => *n,
        None => {
            let n = w.next;
            w.next = w.next.wrapping_add(1).max(1);
            w.numbers.insert(t, n);
            n
        }
    };
    w.handles.insert(n, t);
    let at = position(t);
    let vel = match w.was.get(&n) {
        Some((when, before)) => {
            let dt = now.duration_since(*when).as_secs_f32();
            if dt > 0.01 && dt < 1.5 { v3((at.x - before.x) / dt, (at.y - before.y) / dt, (at.z - before.z) / dt) } else { V3::default() }
        }
        None => V3::default(),
    };
    w.was.insert(n, (now, at));
    let dead = yes(call(id::IS_DEAD, &with(t, &[])));
    let health = super::super::super::int(call(id::HEALTH, &with(t, &[])));
    let mut out = WorldThing {
        id: n,
        kind,
        flags: if dead { proto::WORLD_DEAD } else { 0 },
        health: (health.clamp(0, 1000) / 10).min(100) as u8,
        model: call(super::super::super::id::MODEL, &with(t, &[]))[0],
        x: at.x,
        y: at.y,
        z: at.z,
        heading: heading(t),
        vx: vel.x,
        vy: vel.y,
        vz: vel.z,
        ..WorldThing::default()
    };
    if kind == proto::WORLD_VEHICLE {
        let rot = super::super::super::from_cells(&call(super::super::super::id::ROTATION, &with(t, &[i(2)])));
        out.pitch = rot.x;
        out.roll = rot.y;
        // A vehicle's yaw (in the rotation's units) where a person's heading goes.
        out.heading = rot.z;
        let driver = super::super::super::thing(call(id::IN_SEAT, &with(t, &[i(-1)])));
        if exists(driver) {
            out.flags |= proto::WORLD_DRIVEN;
            out.driver = call(super::super::super::id::MODEL, &with(driver, &[]))[0];
        }
    }
    if law_model(if kind == proto::WORLD_PERSON { out.model } else { out.driver }) {
        out.flags |= proto::WORLD_LAW;
    }
    if publishing_story && yes(call(id::IS_MISSION_ENTITY, &with(t, &[]))) {
        out.flags |= proto::WORLD_STORY;
    }
    out
}

/// Each script frame: whether this game makes traffic here, this player's world things sent, and the copies
/// of others' made, moved and put away. `others`: the other players (number, metres away); `taken`: where
/// the copies of players' own vehicles are (and their models).
pub(super) fn frame(me: Thing, my_id: u16, host: u16, here: V3, others: &[(u16, f32)], taken: &[(V3, u64)], ours: &[Thing], wanted: bool, now: Instant, dt: f32) {
    if my_id == 0 {
        return;
    }
    // Who makes the traffic.
    let was = MAKER.load(Ordering::Relaxed);
    let maker_now = maker(my_id, others, was);
    if maker_now != was {
        MAKER.store(maker_now, Ordering::Relaxed);
        log(&format!("multiplayer: {} makes the traffic and people here", if maker_now { "this game" } else { "another player's game" }));
    }
    if !maker_now {
        for n in IDS {
            call(n, &[f(0.0)]);
        }
    }
    let mut guard = world();
    let w = guard.as_mut().expect("made above");
    // This player's world things, looked for and sent (only with someone near to see them).
    let anyone = others.iter().any(|(_, m)| *m <= proto::NEAR_METRES);
    if anyone && w.scanned.is_none_or(|t| now.duration_since(t) >= SCAN_EVERY) {
        w.scanned = Some(now);
        let mut ours: Vec<Thing> = ours.to_vec();
        ours.extend(w.copies.values().flat_map(|c| [c.thing, c.driver]));
        let publishing_story = story_actors() && my_id == host;
        let (cars, people) = scan(me, here, wanted || publishing_story, &ours);
        // Where this game makes none, what it still has near (its own leftovers) goes, every 2 s; the police
        // stay while this player is wanted.
        if !maker_now && w.cleared.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2)) {
            w.cleared = Some(now);
            let mut gone = 0;
            for c in &cars {
                let driver = super::super::super::thing(call(id::IN_SEAT, &with(*c, &[i(-1)])));
                if !wanted && !yes(call(id::IS_MISSION_ENTITY, &with(*c, &[]))) && !(exists(driver) && yes(call(id::IS_MISSION_ENTITY, &with(driver, &[])))) && super::super::delete(*c) {
                    if exists(driver) {
                        super::super::delete(driver);
                    }
                    gone += 1;
                }
            }
            if !wanted {
                for p in &people {
                    if !yes(call(id::IS_MISSION_ENTITY, &with(*p, &[]))) && super::super::delete(*p) {
                        gone += 1;
                    }
                }
            }
            if gone > 0 {
                log(&format!("multiplayer: {gone} of this game's own cars and people cleared (another player's game makes them here)"));
            }
        }
        let keep: Vec<Thing> = cars.iter().chain(people.iter()).copied().filter(|t| exists(*t)).collect();
        w.numbers.retain(|t, _| keep.contains(t));
        let live: Vec<u16> = w.numbers.values().copied().collect();
        w.was.retain(|n, _| live.contains(n));
        w.handles.retain(|n, _| live.contains(n));
        let mut list = Vec::new();
        for c in cars.into_iter().filter(|t| exists(*t)) {
            list.push(describe(w, c, proto::WORLD_VEHICLE, now, publishing_story));
        }
        for p in people.into_iter().filter(|t| exists(*t)) {
            list.push(describe(w, p, proto::WORLD_PERSON, now, publishing_story));
        }
        list.sort_by_key(priority);
        let mut counts = [0usize; 2];
        list.retain(|t| {
            let count = &mut counts[usize::from(t.kind == proto::WORLD_VEHICLE)];
            *count += 1;
            *count <= MOST_SENT
        });
        w.mine = list;
    }
    // 1.1.3B64: for the log, every 10 s: what this game sends and draws of the shared world.
    if w.logged.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(10)) {
        w.logged = Some(now);
        let heard = SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |m| m.iter().filter(|(k, (when, _))| k.0 != my_id && now.duration_since(*when) < COPY_STALE).count());
        if anyone || heard > 0 || !w.copies.is_empty() {
            let cars = w.mine.iter().filter(|t| t.kind == proto::WORLD_VEHICLE).count();
            log(&format!(
                "multiplayer: shared world: sending {cars} cars and {} people{}; {heard} of others' heard, {} drawn here, {} being made",
                w.mine.len() - cars,
                if wanted { " (wanted: police included)" } else { "" },
                w.copies.len(),
                w.making.len()
            ));
        }
    }
    if anyone && !w.mine.is_empty() && w.sent.is_none_or(|t| now.duration_since(t) >= SEND_EVERY) {
        w.sent = Some(now);
        // Between scans, where each is now (their velocity carries it on).
        let mut out = Vec::new();
        for chunk in w.mine.chunks(proto::WORLD_CHUNK) {
            let things: Vec<WorldThing> = chunk
                .iter()
                .map(|t| match w.handles.get(&t.id) {
                    Some(h) if exists(*h) => {
                        let p = position(*h);
                        WorldThing { x: p.x, y: p.y, z: p.z, ..*t }
                    }
                    _ => *t,
                })
                .collect();
            out.push(proto::Msg::World { from: 0, things });
        }
        super::shared().world_out.extend(out);
    }
    // Others' world things: copies made, moved, and put away.
    let seen: Vec<((u16, u16), WorldThing)> = {
        let s = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        s.as_ref().map(|m| m.iter().filter(|(_, (when, _))| now.duration_since(*when) < COPY_STALE).map(|(k, (_, t))| (*k, *t)).collect()).unwrap_or_default()
    };
    let mut candidates: Vec<_> = seen.iter().filter(|(k, t)| k.0 != my_id
        && (t.flags & proto::WORLD_STORY == 0 || (story_actors() && k.0 == host))
        && draw_it(t, here, taken)).collect();
    candidates.sort_by(|(ka, a), (kb, b)| {
        let distance = |t: &WorldThing| (t.x-here.x).powi(2) + (t.y-here.y).powi(2) + (t.z-here.z).powi(2);
        priority(a).cmp(&priority(b)).then_with(|| distance(a).total_cmp(&distance(b))).then(ka.cmp(kb))
    });
    let wanted_keys: Vec<_> = candidates.into_iter().take(MOST_COPIES).map(|(key, _)| *key).collect();
    // Gone (stale, far, or the owner left): put away.
    let stale: Vec<(u16, u16)> = w.copies.keys().filter(|k| !wanted_keys.contains(k)).copied().collect();
    for k in stale {
        if let Some(c) = w.copies.remove(&k) {
            super::super::delete(c.driver);
            super::super::delete(c.thing);
        }
    }
    w.making.retain(|k| wanted_keys.contains(k) && !w.copies.contains_key(k));
    for k in &wanted_keys {
        if !w.copies.contains_key(k) && !w.making.contains(k) && w.copies.len() + w.making.len() < MOST_COPIES {
            w.making.push_back(*k);
        }
    }
    if !w.job_out && !w.making.is_empty() {
        w.job_out = true;
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::WorldCopy);
    }
    let mut hits = Vec::new();
    let mut revive = Vec::new();
    for (k, t) in &seen {
        let Some(c) = w.copies.get_mut(k) else { continue };
        if !exists(c.thing) {
            continue;
        }
        match_copy(c, t, dt, now);
        // Killed or wrecked here while it lives there: told to its owner (once).
        let dead_here = yes(call(id::IS_DEAD, &with(c.thing, &[])));
        if dead_here && t.flags & (proto::WORLD_DEAD | proto::WORLD_STORY) == proto::WORLD_STORY {
            revive.push(*k);
        }
        if dead_here && t.flags & (proto::WORLD_DEAD | proto::WORLD_STORY) == 0 && !c.told {
            c.told = true;
            hits.push(What::WorldHit { owner: k.0, id: k.1, kind: proto::WORLD_KILLED });
        }
    }
    for k in revive {
        if let Some(copy) = w.copies.remove(&k) {
            super::super::delete(copy.driver);
            super::super::delete(copy.thing);
        }
    }
    drop(guard);
    for h in hits {
        super::send_event(h);
    }
}

/// A copy moved to match its thing: a vehicle by its velocity (nudged when 3 m off, put there past 15 m)
/// and turned to its tilt and heading; a person walked (put there past 12 m); killed when it died there.
fn match_copy(c: &mut Copy, t: &WorldThing, dt: f32, now: Instant) {
    let should = v3(t.x + t.vx * 0.1, t.y + t.vy * 0.1, t.z + t.vz * 0.1);
    let cur = position(c.thing);
    let off = super::minus(should, cur);
    let gap = super::length(off);
    if t.flags & proto::WORLD_DEAD != 0 {
        if !yes(call(id::IS_DEAD, &with(c.thing, &[]))) {
            if c.kind == proto::WORLD_VEHICLE {
                call(super::sync::cmd::EXPLODE_VEHICLE, &with(c.thing, &[b(true), b(false)]));
            } else {
                call(super::super::super::id::SET_HEALTH, &with(c.thing, &[i(0), 0, 0, b(false), b(false)]));
            }
        }
        return;
    }
    if c.kind == proto::WORLD_PERSON && t.flags & proto::WORLD_STORY != 0 && c.last_health != Some(t.health) {
        if !yes(call(id::IS_DEAD, &with(c.thing, &[]))) {
            let health = (i32::from(t.health) * 10).max(1);
            call(super::super::super::id::SET_HEALTH, &with(c.thing, &[i(health), 0, 0, b(false), b(false)]));
            c.last_health = Some(t.health);
        }
    }
    if c.kind == proto::WORLD_VEHICLE {
        if gap > 15.0 {
            super::put_exact(c.thing, should);
        } else if gap > 3.0 {
            super::nudge(c.thing, super::plus(cur, off, super::pull(dt)));
        }
        super::set_velocity(c.thing, super::drive_velocity(v3(t.vx, t.vy, t.vz), off));
        let st = State { pitch: t.pitch, roll: t.roll, yaw: t.heading, ..State::default() };
        super::blend_rotation(c.thing, &st, gap > 15.0, dt);
        return;
    }
    if gap > 12.0 {
        super::put_exact(c.thing, should);
        c.walking = false;
        return;
    }
    let speed = (t.vx * t.vx + t.vy * t.vy).sqrt();
    let flat = (off.x * off.x + off.y * off.y).sqrt();
    if speed > 0.4 || flat > 1.5 {
        let vel = if speed > 0.4 { v3(t.vx, t.vy, t.vz) } else { v3(off.x, off.y, 0.0) };
        let aim = super::walk_aim(should, vel);
        let p = super::pace(speed.max(if speed > 0.4 { 0.0 } else { flat }));
        let turned = super::length(super::minus(aim, c.aim)) > 3.0;
        let stale = c.steered.is_none_or(|s| now.duration_since(s) >= Duration::from_secs(3));
        if !c.walking || turned || stale {
            c.steered = Some(now);
            c.aim = aim;
            call(super::WALK_TO, &super::walk_args(c.thing, aim, p));
            c.walking = true;
        }
    } else if c.walking {
        call(id::CLEAR_TASKS, &with(c.thing, &[b(false), b(false)]));
        call(id::SET_HEADING, &with(c.thing, &[f(t.heading)]));
        c.walking = false;
    }
}

/// A kill or wreck of one of this player's world things by another player: done here too.
pub(super) fn hit(id_: u16, kind: u8) {
    if kind != proto::WORLD_KILLED {
        return;
    }
    let guard = world();
    let Some(w) = guard.as_ref() else { return };
    if !w.mine.iter().any(|t| t.id == id_ && t.flags & proto::WORLD_STORY == 0) { return; }
    let Some(t) = w.handles.get(&id_).copied() else { return };
    drop(guard);
    if !exists(t) || yes(call(id::IS_DEAD, &with(t, &[]))) {
        return;
    }
    if yes(call(id::IS_A_PERSON, &with(t, &[]))) {
        call(super::super::super::id::SET_HEALTH, &with(t, &[i(0), 0, 0, b(false), b(false)]));
    } else {
        call(super::sync::cmd::EXPLODE_VEHICLE, &with(t, &[b(true), b(false)]));
    }
}

/// The job that makes the next copy waiting (its model loaded; a vehicle with its driver).
pub(crate) fn make_job() -> String {
    let (key, thing) = {
        let mut guard = world();
        let w = guard.as_mut().expect("made above");
        let Some(key) = w.making.pop_front() else {
            w.job_out = false;
            return "nothing to make".into();
        };
        let seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        match seen.as_ref().and_then(|m| m.get(&key)) {
            Some((_, t)) => (key, *t),
            None => {
                w.job_out = false;
                return "gone before it was made".into();
            }
        }
    };
    let at = v3(thing.x, thing.y, thing.z);
    let loaded = load_model(thing.model, 4000);
    let made = if !loaded {
        Err("its model didn't load".to_string())
    } else if thing.kind == proto::WORLD_VEHICLE {
        let yaw_as_heading = if super::rotation_turn() > 7.0 { thing.heading.to_radians() } else { thing.heading };
        super::super::make_vehicle(thing.model, at, yaw_as_heading).map(|v| {
            let mut driver: Thing = [0, 0];
            if thing.flags & proto::WORLD_DRIVEN != 0 && thing.driver != 0 && load_model(thing.driver, 3000) {
                if let Ok(d) = make_person(thing.driver, at, 0.0) {
                    call(super::super::super::id::INTO_VEHICLE, &[d[0], d[1], v[0], v[1], i(-1)]);
                    call(super::BLOCK_EVENTS, &with(d, &[b(true)]));
                    driver = d;
                }
                model_done(thing.driver);
            }
            (v, driver)
        })
    } else {
        make_person(thing.model, at, thing.heading).map(|p| {
            call(super::BLOCK_EVENTS, &with(p, &[b(true)]));
            (p, [0, 0])
        })
    };
    if loaded {
        model_done(thing.model);
    }
    let mut guard = world();
    let w = guard.as_mut().expect("made above");
    let line = match made {
        Ok((t, driver)) => {
            // Kept, as the trainer's own (so it's never sent on as this player's world thing).
            for k in [t, driver] {
                if exists(k) {
                    call(id::KEEP, &with(k, &[b(true), b(true)]));
                }
            }
            call(super::sync::cmd::LOAD_COLLISION, &with(t, &[b(true)]));
            w.copies.insert(
                key,
                Copy { thing: t, driver, kind: thing.kind, told: false, last_health: None, walking: false, aim: V3::default(), steered: None },
            );
            format!("made a copy of player {}'s world thing {} (model {:#x})", key.0, key.1, thing.model)
        }
        Err(e) => format!("couldn't copy player {}'s world thing {}: {e}", key.0, key.1),
    };
    w.job_out = false;
    if !w.making.is_empty() {
        w.job_out = true;
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::WorldCopy);
    }
    line
}

/// Everything put away (leaving the server), and this game makes traffic again.
pub(super) fn clear() {
    MAKER.store(true, Ordering::Relaxed);
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let mut guard = world();
    if let Some(w) = guard.as_mut() {
        for (_, c) in w.copies.drain() {
            super::super::delete(c.driver);
            super::super::delete(c.thing);
        }
        w.making.clear();
        w.mine.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_number_nearby_makes_the_traffic() {
        // Player 3 alone, or with only higher numbers near: makes it.
        assert!(maker(3, &[], true));
        assert!(maker(3, &[(5, 10.0), (2, 900.0)], true));
        // A lower number within 300 m: doesn't.
        assert!(!maker(3, &[(2, 250.0)], true));
        // Not making it: starts again only past 350 m.
        assert!(!maker(3, &[(2, 320.0)], false));
        assert!(maker(3, &[(2, 360.0)], false));
        assert!(maker(3, &[(2, 320.0)], true));
    }

    #[test]
    fn copies_are_drawn_near_and_not_over_a_players_own_vehicle() {
        let t = WorldThing { model: 77, x: 10.0, y: 0.0, z: 0.0, ..WorldThing::default() };
        assert!(draw_it(&t, v3(0.0, 0.0, 0.0), &[]));
        assert!(!draw_it(&t, v3(500.0, 0.0, 0.0), &[]));
        assert!(!draw_it(&t, v3(0.0, 0.0, 0.0), &[(v3(11.0, 1.0, 0.0), 77)]));
        assert!(draw_it(&t, v3(0.0, 0.0, 0.0), &[(v3(11.0, 1.0, 0.0), 78)]));
    }
}
