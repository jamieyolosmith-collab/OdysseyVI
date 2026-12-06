//! OdysseyVI 1.1.3B55: more of each player shared with the room.
//!
//! What this player is doing goes out in each state: health, wanted level, moves (jumping, climbing, swimming,
//! diving, falling, skydiving, getting into a vehicle, fighting), invisible, god mode, explosive bullets, a
//! wrecked vehicle, the trainer animation playing, and their bodyguards. Here, each other player's person
//! copies it: the game's own jump, climb and skydive; the animation; their bodyguards made and following them;
//! their vehicle blowing up when theirs did; its front wheels turned as they turn.
//!
//! Hits: the others' people here can be hurt (with a lot of health, topped up each frame), so when this player
//! punches, rams or blows one up, the damage is seen and sent to that player as a hit, which they take (unless
//! "Their shots can hurt me" is off). Bullets aren't sent as hits: they're fired on each player's side already.
//!
//! Markers: a ping (Num /) where this player points, or their map waypoint (the Multiplayer page), shown to
//! everyone over the spot and on the radar for a while.
//!
//! 1.1.3B56: their vehicle's doors, tyres and windows, their parachute, their reloads and their falls copied.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::proto::{self, State, What};
use super::super::super::{Thing, V3, b, call, cells, f, i, int, is, log, position, v3, with, yes};
use super::super::{JOBS, Job, exists, id, load_model, make_person, model_done};
use super::{Avatar, send_event};

pub(super) mod cmd {
    pub const JUMPING: u64 = 0xFF5F_4068_3125_43A6; // (person) -> bool
    pub const CLIMBING: u64 = 0xB740_19DC_AC17_34B0; // (person) -> bool
    pub const SWIMMING: u64 = 0xED6A_4B3D_621C_D89C; // (person) -> bool
    pub const DIVING: u64 = 0x9010_64EE_AAD8_47DB; // (person) -> bool
    pub const RAGDOLLING: u64 = 0xA7E3_A4AA_B81B_1688; // (person) -> bool
    pub const FREEFALL: u64 = 0xF0E3_EDFF_8231_7425; // (person) -> bool
    pub const GETTING_IN: u64 = 0xA8DD_B871_44F9_D4D4; // (person) -> bool
    pub const MELEE: u64 = 0xE152_AEA6_B1DF_64D3; // (person) -> bool
    pub const WANTED: u64 = 0xF674_0262_543A_CD06; // (player person) -> int
    pub const JUMP: u64 = 0xFB1F_984E_F51B_F79E; // (person, bool)
    pub const CLIMB: u64 = 0xBCAE_ED0E_7626_033D; // (person, bool)
    pub const SKY_DIVE: u64 = 0x1AC9_4F5F_9FE8_C930; // (person, bool)
    pub const ENTER_VEHICLE: u64 = 0xB92F_6357_3DF1_AF55; // (person, vehicle, timeout, seat, speed, flags)
    pub const LEAVE_VEHICLE: u64 = 0x5B6F_41FD_2C24_319E; // (person, vehicle, flags, person, &any, int)
    pub const EXPLODE_VEHICLE: u64 = 0x13A8_9628_8A23_1261; // (vehicle, audible, invisible, by)
    pub const STEER_BIAS: u64 = 0x1611_B03C_7B25_51EE; // (vehicle, -1..1)
    pub const APPLY_DAMAGE: u64 = 0x29C0_E72B_968E_A831; // (person, amount, int, by, bool, weapon)
    pub const DAMAGED_BY: u64 = 0xEEBC_5379_8491_8413; // (entity, by, bool, bool) -> bool
    pub const CLEAR_DAMAGE: u64 = 0xB231_02F0_44E6_5382; // (entity)
    pub const AIM_WALK: u64 = 0xC7A4_753F_EECE_A54C; // (person, to, aim at, radius, slow distance, nav, blend, pattern, entity)
    pub const EXPLOSION: u64 = 0x6256_DACF_8290_A709; // (position, kind, scale, audible, invisible, shake)
    // 1.1.3B56.
    pub const DOOR_FULLY_OPEN: u64 = 0xC385_6EF8_851E_6EEB; // (vehicle, door) -> bool
    pub const DOOR_SHUT: u64 = 0xE02F_15F6_95C3_DB46; // (vehicle, door, at once)
    pub const TYRE_BURST: u64 = 0x0522_993D_5719_2214; // (vehicle, tyre, completely) -> bool
    pub const BURST_TYRE: u64 = 0x7EBE_F0D1_E7E8_8C8D; // (vehicle, tyre, on the rim, damage)
    pub const WINDOW_INTACT: u64 = 0xC1FA_4ED3_F186_EF59; // (vehicle, window) -> bool
    pub const REMOVE_WINDOW: u64 = 0xEA0D_220E_8BA0_EA5D; // (vehicle, window)
    pub const LOAD_COLLISION: u64 = 0x12B7_F8D1_6461_1CE5; // (entity, bool): the world's ground loaded around it
    pub const RAGDOLL_FROM_PLAYER: u64 = 0x16F5_45DA_2066_C11A; // (person, bool): knocked over by someone walking into them
    pub const PUSH: u64 = 0xCCC0_F63B_0EA1_70A2; // (entity, kind, force, offset, bone, way relative, ignore up, force relative, bool, bool)
    pub const PARACHUTE_STATE: u64 = 0x8336_8649_8630_267D; // (person) -> int
    pub const OPEN_PARACHUTE: u64 = 0xF4B8_DDDE_E91B_D17F; // (person)
    pub const RELOADING: u64 = 0x739B_A6AE_DB4E_FF39; // (person) -> bool
    pub const RELOAD: u64 = 0x0081_04EC_861E_1AEE; // (person) -> bool
    pub const GETTING_UP: u64 = 0x0D0F_F113_D58B_1E2A; // (person) -> bool
    // 1.1.3B57.
    pub const ROOM_KEY: u64 = 0x14AD_5039_F891_B91F; // (entity) -> room key
    pub const FORCE_ROOM: u64 = 0xB368_96BA_43D6_5676; // (entity, room key)
    pub const CLEAR_ROOM: u64 = 0x4035_EC57_5E89_D2A4; // (entity)
    pub const NO_LONGER_NEEDED: u64 = 0xE9D4_698B_B68E_2D07; // (&entity): left to the game
    pub const VEHICLE_WEAPON: u64 = 0x32C7_CD23_EFE8_A7D4; // (person, &weapon) -> bool
    pub const SEAT_FREE: u64 = 0x355B_131B_1FAD_3E4E; // (vehicle, seat) -> bool
    pub const PASSENGERS: u64 = 0xEA19_D1F9_563A_A0E3; // (vehicle) -> how many passengers it seats
    // 1.1.3B61.
    pub const PROJECTILE_OF: u64 = 0x9EFA_5952_6A87_6795; // (person, weapon, distance, &where, &projectile, ?, theirs only) -> bool
}

/// Every command number here (for the hook's check).
pub(crate) const IDS: [u64; 43] = [
    cmd::JUMPING,
    cmd::CLIMBING,
    cmd::SWIMMING,
    cmd::DIVING,
    cmd::RAGDOLLING,
    cmd::FREEFALL,
    cmd::GETTING_IN,
    cmd::MELEE,
    cmd::WANTED,
    cmd::JUMP,
    cmd::CLIMB,
    cmd::SKY_DIVE,
    cmd::ENTER_VEHICLE,
    cmd::LEAVE_VEHICLE,
    cmd::EXPLODE_VEHICLE,
    cmd::STEER_BIAS,
    cmd::APPLY_DAMAGE,
    cmd::DAMAGED_BY,
    cmd::CLEAR_DAMAGE,
    cmd::AIM_WALK,
    cmd::EXPLOSION,
    cmd::DOOR_FULLY_OPEN,
    cmd::DOOR_SHUT,
    cmd::TYRE_BURST,
    cmd::BURST_TYRE,
    cmd::WINDOW_INTACT,
    cmd::REMOVE_WINDOW,
    cmd::LOAD_COLLISION,
    cmd::RAGDOLL_FROM_PLAYER,
    cmd::PUSH,
    cmd::PARACHUTE_STATE,
    cmd::OPEN_PARACHUTE,
    cmd::RELOADING,
    cmd::RELOAD,
    cmd::GETTING_UP,
    cmd::ROOM_KEY,
    cmd::FORCE_ROOM,
    cmd::CLEAR_ROOM,
    cmd::NO_LONGER_NEEDED,
    cmd::VEHICLE_WEAPON,
    cmd::SEAT_FREE,
    cmd::PASSENGERS,
    cmd::PROJECTILE_OF,
];

/// The health another player's person is kept at here (topped up each frame), so a hit is seen, never felt.
pub(super) const AVATAR_HEALTH: i32 = 10_000;

// ---------------------------------------------------------------------------------------------------------
// This player, out.

/// What this player is doing, for their state: health (0-100), wanted level, moves, animation, bodyguards
/// (how many, their model).
pub(super) fn local(me: Thing, my_vehicle: Thing, moving: bool) -> (u8, u8, u16, u16, u8, u64) {
    let ask = |n: u64, t: Thing| yes(call(n, &with(t, &[])));
    let health = int(call(super::super::id::HEALTH, &with(me, &[])));
    let max = int(call(super::super::id::MAX_HEALTH, &with(me, &[b(false)]))).max(1);
    let health = (i64::from(health.max(0)) * 100 / i64::from(max)).clamp(0, 100) as u8;
    let wanted = int(call(cmd::WANTED, &with(me, &[]))).clamp(0, 5) as u8;
    let mut moves = 0;
    for (n, bit) in [
        (cmd::JUMPING, proto::MOVE_JUMPING),
        (cmd::CLIMBING, proto::MOVE_CLIMBING),
        (cmd::SWIMMING, proto::MOVE_SWIMMING),
        (cmd::DIVING, proto::MOVE_DIVING),
        (cmd::RAGDOLLING, proto::MOVE_RAGDOLL),
        (cmd::FREEFALL, proto::MOVE_FREEFALL),
        (cmd::GETTING_IN, proto::MOVE_ENTERING),
        (cmd::MELEE, proto::MOVE_MELEE),
    ] {
        if ask(n, me) {
            moves |= bit;
        }
    }
    if super::super::super::held(super::super::super::Held::Invisible) {
        moves |= proto::MOVE_INVISIBLE;
    }
    if super::super::super::super::god_on() {
        moves |= proto::MOVE_GOD;
    }
    if super::super::super::held(super::super::super::Held::ExplosiveAim) {
        moves |= proto::MOVE_EXPLOSIVE;
    }
    if is(my_vehicle) && ask(id::IS_DEAD, my_vehicle) {
        moves |= proto::MOVE_WRECKED;
    }
    // 1.1.3B56: the parachute open (the game's states 1, opening, and 2, open), and reloading.
    if !is(my_vehicle) && matches!(int(call(cmd::PARACHUTE_STATE, &with(me, &[]))), 1 | 2) {
        moves |= proto::MOVE_PARACHUTE;
    }
    if ask(cmd::RELOADING, me) {
        moves |= proto::MOVE_RELOADING;
    }
    let anim = super::super::my_animation(moving);
    let guards = super::super::guard_people();
    let guard_model = guards.first().map_or(0, |g| call(super::super::super::id::MODEL, &with(*g, &[]))[0]);
    (health, wanted, moves, anim, guards.len().min(7) as u8, guard_model)
}

// ---------------------------------------------------------------------------------------------------------
// The others, here.

/// Their moves copied (the game's own jump, climb, skydive as they start), invisibility, the animation they
/// play, their vehicle blowing up, and their bodyguards.
pub(super) fn apply(a: &mut Avatar, player: u16, st: &State, now: Instant) {
    let started = |bit: u16| st.moves & bit != 0 && a.moves_seen & bit == 0;
    let p = a.person;
    if st.vehicle == 0 {
        if started(proto::MOVE_JUMPING) {
            call(cmd::JUMP, &with(p, &[b(false)]));
        }
        if started(proto::MOVE_CLIMBING) {
            call(cmd::CLIMB, &with(p, &[b(false)]));
        }
        if started(proto::MOVE_FREEFALL) {
            call(cmd::SKY_DIVE, &with(p, &[b(true)]));
        }
        // 1.1.3B56: their parachute opened (only while theirs is falling here too), their reload, and their
        // fall: knocked over here when they went over there and theirs is still standing.
        if started(proto::MOVE_PARACHUTE) && yes(call(cmd::FREEFALL, &with(p, &[]))) {
            call(cmd::OPEN_PARACHUTE, &with(p, &[]));
        }
        if started(proto::MOVE_RELOADING) {
            call(cmd::RELOAD, &with(p, &[]));
        }
        // Once a fall, as soon as their person is on foot here (out of any vehicle).
        if st.moves & proto::MOVE_RAGDOLL == 0 {
            a.knocked = false;
        } else if !a.knocked && !is(super::vehicle_of(p)) {
            a.knocked = true;
            if !yes(call(cmd::RAGDOLLING, &with(p, &[]))) {
                let [f0, f1] = cells(knock_over(st.vx, st.vy, super::radians(st.heading)));
                let [o0, o1] = cells(v3(0.0, 0.0, 0.6));
                call(cmd::PUSH, &with(p, &[i(1), f0, f1, o0, o1, i(0), b(false), b(true), b(true), b(false), b(true)]));
            }
        }
    }
    a.moves_seen = st.moves;
    // Invisible when they are (and not made visible again by the twice-a-second check).
    let invisible = st.moves & proto::MOVE_INVISIBLE != 0;
    if invisible != a.invisible {
        a.invisible = invisible;
        // (1.1.3B56: and not while waiting, hidden, for their vehicle.)
        super::super::super::set(super::super::super::id::VISIBLE, p, !invisible && !a.waiting);
    }
    // The animation: started when it changes, while they stand.
    if st.anim != a.anim_seen && st.vehicle == 0 {
        a.anim_seen = st.anim;
        super::super::play_on(p, st.anim);
        if st.anim != proto::NO_ANIM {
            a.walking = false;
        }
    }
    // Their vehicle blown up when theirs is wrecked (once).
    if st.moves & proto::MOVE_WRECKED != 0 && exists(a.vehicle) && !a.exploded {
        a.exploded = true;
        super::super::super::set(super::super::super::id::INVINCIBLE, a.vehicle, false);
        call(cmd::EXPLODE_VEHICLE, &[a.vehicle[0], a.vehicle[1], b(true), b(false), p[0], p[1]]);
        log(&format!("multiplayer: player {player}'s vehicle blew up"));
    }
    if st.moves & proto::MOVE_WRECKED == 0 && st.vehicle == 0 {
        a.exploded = false;
    }
    guards(a, player, st, now);
}

/// The push that knocks their person over the way they were going (backwards when standing): a shove at
/// the shoulders, as much as running into a wall.
pub(crate) fn knock_over(vx: f32, vy: f32, heading: f32) -> V3 {
    let flat = vx.hypot(vy);
    let (x, y) = if flat > 0.5 { (vx / flat, vy / flat) } else { (heading.sin(), -heading.cos()) };
    v3(x * 6.0, y * 6.0, 0.0)
}

/// The doors, tyres and windows read and matched (the game's numbers: doors 0-5 with the bonnet and boot,
/// tyres 0-5, windows 0-7 with the windscreens).
const DOORS: i32 = 6;
const TYRES: i32 = 6;
const WINDOWS: i32 = 8;

/// A vehicle's doors fully open, tyres burst and windows broken (gone), a bit each.
fn read_parts(v: Thing) -> (u8, u8, u8) {
    let (mut doors, mut tyres, mut windows) = (0u8, 0u8, 0u8);
    for n in 0..DOORS {
        if yes(call(cmd::DOOR_FULLY_OPEN, &with(v, &[i(n)]))) {
            doors |= 1 << n;
        }
    }
    for n in 0..TYRES {
        if yes(call(cmd::TYRE_BURST, &with(v, &[i(n), b(false)]))) {
            tyres |= 1 << n;
        }
    }
    for n in 0..WINDOWS {
        if !yes(call(cmd::WINDOW_INTACT, &with(v, &[i(n)]))) {
            windows |= 1 << n;
        }
    }
    (doors, tyres, windows)
}

/// This player's vehicle's parts, for their state: read about seven times a second.
static PARTS: Mutex<Option<(Instant, Thing, (u8, u8, u8))>> = Mutex::new(None);

pub(super) fn parts(v: Thing, now: Instant) -> (u8, u8, u8) {
    if !is(v) {
        return (0, 0, 0);
    }
    let mut kept = PARTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, was, p)) = *kept {
        if was == v && now.duration_since(t) < Duration::from_millis(150) {
            return p;
        }
    }
    let p = read_parts(v);
    *kept = Some((now, v, p));
    p
}

/// What changes to make to one part (by bit) so `have` becomes `want`: (to open/burst/break, to shut/fix).
pub(crate) fn part_changes(have: u8, want: u8, count: i32) -> (Vec<i32>, Vec<i32>) {
    let on = (0..count).filter(|n| want & (1 << n) != 0 && have & (1 << n) == 0).collect();
    let off = (0..count).filter(|n| want & (1 << n) == 0 && have & (1 << n) != 0).collect();
    (on, off)
}

/// Their vehicle's doors, tyres and windows matched here: as theirs change, and once a second against what's
/// really on it here (doors also move by themselves). Doors are left alone while their person gets in or
/// out (the game opens and shuts them for that). A broken window comes back only when the vehicle is
/// repaired (when theirs was).
pub(super) fn match_parts(a: &mut Avatar, st: &State, now: Instant) {
    let v = a.vehicle;
    if !exists(v) || st.seat != -1 {
        return;
    }
    let (mut doors, mut tyres, mut windows) = match a.parts {
        Some((t, d, ty, w)) if t == v => (d, ty, w),
        _ => (0, 0, 0),
    };
    if a.parts_read.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1)) {
        a.parts_read = Some(now);
        (doors, tyres, windows) = read_parts(v);
    }
    let busy = a.entering_until.is_some() || a.leaving_until.is_some() || st.moves & proto::MOVE_ENTERING != 0;
    if !busy {
        let (open, shut) = part_changes(doors, st.doors, DOORS);
        for n in open {
            call(super::super::super::id::DOOR_OPEN, &with(v, &[i(n), b(false), b(false)]));
        }
        for n in shut {
            call(cmd::DOOR_SHUT, &with(v, &[i(n), b(false)]));
        }
        doors = st.doors;
    }
    let (burst, fixed) = part_changes(tyres, st.tyres, TYRES);
    for n in burst {
        call(cmd::BURST_TYRE, &with(v, &[i(n), b(false), f(1000.0)]));
    }
    for n in fixed {
        call(super::super::super::id::TYRE_FIXED, &with(v, &[i(n)]));
    }
    let (broken, _) = part_changes(windows, st.windows, WINDOWS);
    for n in broken {
        call(cmd::REMOVE_WINDOW, &with(v, &[i(n)]));
    }
    a.parts = Some((v, doors, st.tyres, windows | st.windows));
}

/// 1.1.3B57: the weapon of the vehicle this player is in (its guns), 0 for none.
pub(super) fn vehicle_weapon(me: Thing) -> u32 {
    #[repr(C, align(16))]
    struct Out([u64; 2]);
    let mut out = Out([0; 2]);
    if yes(call(cmd::VEHICLE_WEAPON, &with(me, &[out.0.as_mut_ptr() as u64]))) { out.0[0] as u32 } else { 0 }
}

/// 1.1.3B57: this player moved from a seat another player had first: to a free passenger seat, else out.
pub(super) fn move_seat(me: Thing, v: Thing) -> String {
    let seats = int(call(cmd::PASSENGERS, &with(v, &[]))).clamp(0, 15);
    for seat in 0..seats {
        if yes(call(cmd::SEAT_FREE, &with(v, &[i(seat)]))) {
            call(super::super::super::id::INTO_VEHICLE, &[me[0], me[1], v[0], v[1], i(seat)]);
            return "That seat was taken first: moved to a free one".into();
        }
    }
    let mut any = [0u64; 4];
    call(cmd::LEAVE_VEHICLE, &[me[0], me[1], v[0], v[1], 0, 0, 0, any.as_mut_ptr() as u64, 0]);
    "That seat was taken first and there's no other: getting out".into()
}

/// 1.1.3B57: their person (and vehicle) in the interior room they're in, so it shows them; out of it when
/// they leave. Put again every 2 seconds while in one.
pub(super) fn match_room(a: &mut Avatar, st: &State, now: Instant) {
    let things = [a.person, a.vehicle];
    if st.room == 0 {
        if a.room != 0 {
            for t in things.into_iter().filter(|t| exists(*t)) {
                call(cmd::CLEAR_ROOM, &with(t, &[]));
            }
            a.room = 0;
            a.room_set = None;
        }
        return;
    }
    if st.room != a.room || a.room_set.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2)) {
        for t in things.into_iter().filter(|t| exists(*t)) {
            call(cmd::FORCE_ROOM, &with(t, &[u64::from(st.room)]));
        }
        a.room = st.room;
        a.room_set = Some(now);
    }
}

/// 1.1.3B61: whether a weapon throws or fires something that flies (a grenade, molotov, sticky bomb, flare,
/// rocket or launcher's round): by its name in the game's weapon list. Their shots aren't replayed along the
/// aim; the thing itself is sent and thrown again on the same arc.
pub(crate) fn flies(weapon: u32) -> bool {
    super::super::weapons::WEAPONS.iter().find(|w| w.0 == weapon).is_some_and(|w| flying_name(w.1))
}

pub(crate) fn flying_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["grenade", "molotov", "sticky", "launcher", "rocket", "flare", "pipe bomb", "proximity mine", "tear gas", "smoke"].iter().any(|k| n.contains(k))
}

/// 1.1.3B61: this player's thrown or fired thing, found as it leaves them: where it first was and when, and
/// the ones already sent.
static THROWN: Mutex<(Option<(Thing, Instant, V3)>, Vec<Thing>)> = Mutex::new((None, Vec::new()));

/// Each frame with a weapon that flies: this player's new projectile looked for, and sent (its start and
/// velocity, measured over its first frames) once.
pub(super) fn send_throws(me: Thing, weapon: u32, now: Instant) {
    if weapon == 0 || !flies(weapon) {
        return;
    }
    #[repr(C, align(16))]
    struct Out([u64; 4]);
    let (mut at, mut thing) = (Out([0; 4]), Out([0; 4]));
    let found = yes(call(cmd::PROJECTILE_OF, &with(me, &[u64::from(weapon), f(80.0), at.0.as_mut_ptr() as u64, thing.0.as_mut_ptr() as u64, b(false), b(true)])));
    let p: Thing = [thing.0[0], thing.0[1]];
    let mut s = THROWN.lock().unwrap_or_else(|e| e.into_inner());
    if !found || !exists(p) || s.1.contains(&p) {
        return;
    }
    let here = position(p);
    match s.0 {
        Some((t, since, first)) if t == p => {
            let dt = now.duration_since(since).as_secs_f32();
            if dt >= 0.04 {
                let v = v3((here.x - first.x) / dt, (here.y - first.y) / dt, (here.z - first.z) / dt);
                s.0 = None;
                s.1.push(p);
                if s.1.len() > 8 {
                    s.1.remove(0);
                }
                drop(s);
                if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
                    super::send_event(What::Throw { weapon, x: first.x, y: first.y, z: first.z, vx: v.x, vy: v.y, vz: v.z });
                }
            }
        }
        _ => s.0 = Some((p, now, here)),
    }
}

/// 1.1.3B61: others' throws waiting to be thrown here (in the frame): who, what.
static THROWS_IN: Mutex<Vec<(u16, What)>> = Mutex::new(Vec::new());

pub(super) fn throw_came(player: u16, what: What) {
    let mut q = THROWS_IN.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() < 16 {
        q.push((player, what));
    }
}

/// Others' throws thrown here: the same thing from the same place at the same speed (theirs, as the owner).
pub(super) fn throw_others(avatars: &std::collections::HashMap<u16, Avatar>) {
    let all: Vec<(u16, What)> = std::mem::take(&mut *THROWS_IN.lock().unwrap_or_else(|e| e.into_inner()));
    for (player, what) in all {
        let What::Throw { weapon, x, y, z, vx, vy, vz } = what else { continue };
        let Some(a) = avatars.get(&player) else { continue };
        let speed = (vx * vx + vy * vy + vz * vz).sqrt();
        if !exists(a.person) || !(1.0..400.0).contains(&speed) {
            continue;
        }
        let [f0, f1] = cells(v3(x, y, z));
        let [t0, t1] = cells(v3(x + vx, y + vy, z + vz));
        call(super::SHOOT_BULLET, &[f0, f1, t0, t1, i(100), b(true), u64::from(weapon), a.person[0], a.person[1], b(true), f(speed), b(false)]);
    }
}

/// The front wheels turned as they turn (from how fast their heading changes), as the game has no reading of
/// a vehicle's steering.
pub(super) fn steer(a: &mut Avatar, yaw: f32, speed: f32, now: Instant) {
    if !exists(a.vehicle) {
        a.last_yaw = None;
        return;
    }
    if let Some((then, before)) = a.last_yaw {
        let dt = now.duration_since(then).as_secs_f32();
        if dt >= 0.05 {
            let turn = super::lerp_angle(before, yaw, 1.0, if yaw.abs() > 7.0 || before.abs() > 7.0 { 360.0 } else { std::f32::consts::TAU }) - before;
            let per_second = if yaw.abs() > 7.0 { turn / dt } else { turn.to_degrees() / dt };
            call(cmd::STEER_BIAS, &with(a.vehicle, &[f(steer_amount(per_second, speed))]));
            a.last_yaw = Some((now, yaw));
        }
    } else {
        a.last_yaw = Some((now, yaw));
    }
}

/// How far the wheels are turned (-1 to 1) for a turn of `degrees_per_second` at `speed` m/s.
pub(crate) fn steer_amount(degrees_per_second: f32, speed: f32) -> f32 {
    if speed < 1.0 || !degrees_per_second.is_finite() {
        return 0.0;
    }
    (degrees_per_second / (20.0 + speed * 2.0)).clamp(-1.0, 1.0)
}

/// Their bodyguards: as many as they have, made of their model (jobs), walking after their person; put
/// beside them when far behind.
fn guards(a: &mut Avatar, player: u16, st: &State, now: Instant) {
    a.guards.retain(|g| exists(*g) && !yes(call(id::IS_DEAD, &with(*g, &[]))));
    let want = usize::from(st.guards.min(7));
    while a.guards.len() > want {
        if let Some(g) = a.guards.pop() {
            super::super::delete(g);
        }
    }
    if a.guards.len() < want && !a.making_guard && st.guard_model != 0 {
        a.making_guard = true;
        JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::AvatarGuard(player));
    }
    if a.guard_steer.is_some_and(|t| now.duration_since(t) < Duration::from_millis(600)) {
        return;
    }
    a.guard_steer = Some(now);
    let lead = position(a.person);
    for (n, g) in a.guards.iter().enumerate() {
        let spot = beside(lead, st.heading, n);
        let at = position(*g);
        let gap = ((at.x - spot.x).powi(2) + (at.y - spot.y).powi(2)).sqrt();
        if gap > 40.0 || (at.z - spot.z).abs() > 10.0 {
            super::put_exact(*g, spot);
        } else if gap > 2.0 {
            let pace = if gap > 12.0 { 3.0 } else if gap > 5.0 { 2.0 } else { 1.0 };
            call(super::WALK_TO, &with(*g, &[f(spot.x), f(spot.y), f(spot.z), f(pace), 20_000, 0, 0, f(0.5), f(0.0), 0]));
        }
    }
}

/// Where a bodyguard walks: behind and to one side of the one they guard, by their number.
pub(crate) fn beside(lead: V3, heading: f32, n: usize) -> V3 {
    let side = if n % 2 == 0 { 1.0 } else { -1.0 };
    let back = 1.8 + (n / 2) as f32 * 1.5;
    let (sin, cos) = super::radians(heading).sin_cos();
    // Forward (-sin, cos), right (cos, sin).
    v3(lead.x + sin * back + cos * side * 1.2, lead.y - cos * back + sin * side * 1.2, lead.z)
}

/// The job that makes one bodyguard of another player's, beside their person.
pub(crate) fn make_guard(player: u16) -> String {
    let done = || {
        if let Some(a) = super::AVATARS.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&player) {
            a.making_guard = false;
        }
    };
    let Some(st) = super::shared().remotes.get(&player).and_then(|r| r.state) else {
        done();
        return String::new();
    };
    let lead = super::AVATARS.lock().unwrap_or_else(|e| e.into_inner()).get(&player).map(|a| (position(a.person), a.guards.len()));
    let Some((lead, n)) = lead else {
        done();
        return String::new();
    };
    if st.guard_model == 0 || !yes(call(id::IS_PERSON_MODEL, &[st.guard_model])) {
        done();
        return String::new();
    }
    load_model(st.guard_model, 6000);
    let made = make_person(st.guard_model, beside(lead, st.heading, n), st.heading);
    model_done(st.guard_model);
    match made {
        Ok(g) if exists(g) => {
            call(id::KEEP, &with(g, &[b(true), b(true)]));
            super::super::super::set(super::super::super::id::INVINCIBLE, g, true);
            call(super::BLOCK_EVENTS, &with(g, &[b(true)]));
            let mut avatars = super::AVATARS.lock().unwrap_or_else(|e| e.into_inner());
            match avatars.get_mut(&player) {
                Some(a) => {
                    a.guards.push(g);
                    a.making_guard = false;
                }
                None => {
                    drop(avatars);
                    super::super::delete(g);
                }
            }
        }
        Ok(_) => done(),
        Err(why) => {
            log(&format!("multiplayer: player {player}'s bodyguard couldn't be made: {why}"));
            done();
        }
    }
    String::new()
}

/// Their person standing and aiming, or walking while aiming, at where they aim (the game's "go to while
/// aiming"), sent again when the aim moves or every second. Whether it's aiming.
pub(super) fn aim(a: &mut Avatar, st: &State, should: V3, now: Instant) -> bool {
    if st.flags & proto::FLAG_AIMING == 0 || st.weapon == 0 || st.vehicle != 0 {
        a.aiming = false;
        return false;
    }
    let at = v3(st.aim_x, st.aim_y, st.aim_z);
    let moved = super::length(super::minus(at, a.aimed_at)) > 1.0;
    let stale = a.steered.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1));
    if !a.aiming || moved || stale {
        a.aiming = true;
        a.aimed_at = at;
        a.steered = Some(now);
        let to = if st.speed > 0.4 { super::walk_aim(should, v3(st.vx, st.vy, st.vz)) } else { should };
        let [t0, t1] = cells(to);
        let [a0, a1] = cells(at);
        call(cmd::AIM_WALK, &[a.person[0], a.person[1], t0, t1, a0, a1, f(0.5), f(0.0), 0, i(1), 0, 0, 0]);
        a.walking = true;
    }
    true
}

// ---------------------------------------------------------------------------------------------------------
// Hits.

/// Hits on this player not yet taken (by whom, how much), from the network thread.
static HITS: Mutex<Vec<(u16, u16)>> = Mutex::new(Vec::new());

/// A hit another player says they gave this player.
pub(super) fn hit_taken(by: u16, amount: u16) {
    let mut hits = HITS.lock().unwrap_or_else(|e| e.into_inner());
    if hits.len() < 32 {
        hits.push((by, amount));
    }
}

/// Each frame: the hits taken (as damage from that player's person here), when they can hurt.
pub(super) fn take_hits(me: Thing, avatars: &std::collections::HashMap<u16, Avatar>) {
    let hits = std::mem::take(&mut *HITS.lock().unwrap_or_else(|e| e.into_inner()));
    if hits.is_empty() || !super::can_be_hurt() {
        return;
    }
    for (by, amount) in hits {
        let from: Thing = avatars.get(&by).map_or([0, 0], |a| a.person);
        call(cmd::APPLY_DAMAGE, &[me[0], me[1], i(i32::from(amount.min(500))), 0, from[0], from[1], b(false), 0]);
        log(&format!("multiplayer: hit by player {by} for {amount}"));
    }
}

/// Damage this player did to another player's person here, by hand or vehicle (not a bullet: shots are
/// fired on their side already): sent to them as a hit. Their person is topped up again either way.
pub(super) fn hits(a: &Avatar, player: u16, me: Thing, my_vehicle: Thing, shot_lately: bool) {
    let health = int(call(super::super::id::HEALTH, &with(a.person, &[])));
    if health >= AVATAR_HEALTH {
        return;
    }
    let by = |t: Thing| is(t) && yes(call(cmd::DAMAGED_BY, &[a.person[0], a.person[1], t[0], t[1], b(true), b(true)]));
    let lost = AVATAR_HEALTH - health.max(0);
    let mine = by(me) || by(my_vehicle);
    if mine && (!shot_lately || is(my_vehicle)) && lost > 0 {
        send_event(What::Hit { target: player, amount: lost.min(500) as u16 });
    }
    call(super::super::super::id::SET_HEALTH, &with(a.person, &[i(AVATAR_HEALTH), 0, 0, b(false), b(false)]));
    call(cmd::CLEAR_DAMAGE, &with(a.person, &[]));
}

// ---------------------------------------------------------------------------------------------------------
// Markers.

/// A marker shown: who set it, their name, a ping or waypoint, where, and until when.
#[derive(Clone, Debug)]
pub(crate) struct Marker {
    pub from: u16,
    pub name: String,
    pub kind: u8,
    pub at: V3,
    pub until: Instant,
}

static MARKERS: Mutex<Vec<Marker>> = Mutex::new(Vec::new());
static PING_ASKED: AtomicBool = AtomicBool::new(false);
static WAYPOINT_ASKED: AtomicBool = AtomicBool::new(false);

/// How long a ping and a shared waypoint are shown.
const PING_FOR: Duration = Duration::from_secs(12);
const WAYPOINT_FOR: Duration = Duration::from_secs(180);

/// Num /: a ping where this player points (sent from the next frame).
pub(crate) fn ask_ping() {
    PING_ASKED.store(true, Ordering::Relaxed);
}

/// The Multiplayer page: this player's map waypoint shared (from the next frame).
pub(crate) fn ask_share_waypoint() {
    WAYPOINT_ASKED.store(true, Ordering::Relaxed);
}

/// A marker from another player (or this one).
pub(super) fn marker(from: u16, name: &str, kind: u8, at: V3) {
    let until = Instant::now() + if kind == proto::PING_WAYPOINT { WAYPOINT_FOR } else { PING_FOR };
    let mut all = MARKERS.lock().unwrap_or_else(|e| e.into_inner());
    // One of each kind a player: the newest.
    all.retain(|m| !(m.from == from && m.kind == kind));
    all.push(Marker { from, name: name.to_string(), kind, at, until });
}

/// The markers up now.
pub(crate) fn markers() -> Vec<Marker> {
    let now = Instant::now();
    let mut all = MARKERS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|m| m.until > now);
    all.clone()
}

/// The newest shared waypoint (for "go to it").
pub(crate) fn last_waypoint() -> Option<Marker> {
    markers().into_iter().filter(|m| m.kind == proto::PING_WAYPOINT).max_by_key(|m| m.until)
}

/// Each frame: a ping or waypoint asked for is worked out and sent.
pub(super) fn send_markers(me: Thing, my_id: u16, my_name: &str) {
    if PING_ASKED.swap(false, Ordering::Relaxed) {
        let at = super::point_at(me);
        send_event(What::Ping { kind: proto::PING_HERE, x: at.x, y: at.y, z: at.z });
        marker(my_id, my_name, proto::PING_HERE, at);
        super::super::super::set_status("Ping sent");
    }
    if WAYPOINT_ASKED.swap(false, Ordering::Relaxed) {
        if yes(call(super::super::super::id::WAYPOINT_SET, &[])) {
            let at = super::super::super::from_cells(&call(super::super::super::id::WAYPOINT, &[]));
            send_event(What::Ping { kind: proto::PING_WAYPOINT, x: at.x, y: at.y, z: at.z });
            marker(my_id, my_name, proto::PING_WAYPOINT, at);
            super::super::super::set_status("Waypoint shared with everyone");
        } else {
            super::super::super::set_status("Set a waypoint on the map first");
        }
    }
}

/// A marker's text over its spot.
pub(crate) fn marker_text(m: &Marker, metres: f32) -> String {
    let what = if m.kind == proto::PING_WAYPOINT { "waypoint" } else { "ping" };
    format!("{}'s {what}  {metres:.0} m", if m.name.is_empty() { "Someone" } else { m.name.as_str() })
}

/// An explosion here for another player's explosive bullet (when they have them on), unless it's at this
/// player and they can't be hurt.
pub(super) fn explosive_shot(st: &State, at: V3, at_me: bool) {
    if st.moves & proto::MOVE_EXPLOSIVE == 0 || (at_me && !super::can_be_hurt()) {
        return;
    }
    let [p0, p1] = cells(at);
    call(cmd::EXPLOSION, &[p0, p1, i(2), f(1.0), b(true), b(false), f(0.5)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapons_that_fly_are_told_by_name() {
        for n in ["Frag Grenade", "Molotov", "Sticky Bomb", "Rocket Launcher", "Compact Grenade Launcher", "40mm Grenade", "66mm Rocket"] {
            assert!(flying_name(n), "{n}");
        }
        for n in ["Assault Rifle", ".50 Cal Pistol", "Aluminum Bat", "9mm"] {
            assert!(!flying_name(n), "{n}");
        }
        assert!(flies(0xC24E_18BF) && !flies(0xA13B_CF8E) && !flies(0));
    }

    #[test]
    fn parts_change_only_where_they_differ() {
        assert_eq!(part_changes(0, 0, 6), (vec![], vec![]));
        assert_eq!(part_changes(0b000_011, 0b100_001, 6), (vec![5], vec![1]));
        // Bits past the count are left alone.
        assert_eq!(part_changes(0, 0b1100_0000, 6), (vec![], vec![]));
        assert_eq!(part_changes(0, 0b1000_0000, 8), (vec![7], vec![]));
    }

    #[test]
    fn a_fall_goes_the_way_they_went_or_backwards() {
        let k = knock_over(3.0, 4.0, 0.0);
        assert!((k.x - 3.6).abs() < 1e-4 && (k.y - 4.8).abs() < 1e-4 && k.z == 0.0);
        // Standing, facing north (heading 0): pushed south.
        let k = knock_over(0.0, 0.0, 0.0);
        assert!(k.x.abs() < 1e-4 && (k.y + 6.0).abs() < 1e-4);
    }

    #[test]
    fn wheels_turn_with_the_turn_and_not_when_stopped() {
        assert_eq!(steer_amount(90.0, 0.5), 0.0);
        assert!(steer_amount(30.0, 10.0) > 0.0 && steer_amount(-30.0, 10.0) < 0.0);
        assert_eq!(steer_amount(10_000.0, 10.0), 1.0);
        assert_eq!(steer_amount(f32::NAN, 10.0), 0.0);
    }

    #[test]
    fn bodyguards_walk_behind_either_side() {
        // Facing north (heading 0): behind is -y, the first guard to the right (+x), the second to the left.
        let lead = v3(0.0, 0.0, 0.0);
        let first = beside(lead, 0.0, 0);
        let second = beside(lead, 0.0, 1);
        assert!(first.y < 0.0 && first.x > 0.0);
        assert!(second.y < 0.0 && second.x < 0.0);
        assert!(beside(lead, 0.0, 2).y < first.y);
    }

    #[test]
    fn markers_keep_the_newest_of_each_kind() {
        marker(9, "Ann", proto::PING_HERE, v3(1.0, 0.0, 0.0));
        marker(9, "Ann", proto::PING_HERE, v3(2.0, 0.0, 0.0));
        marker(9, "Ann", proto::PING_WAYPOINT, v3(3.0, 0.0, 0.0));
        let mine: Vec<Marker> = markers().into_iter().filter(|m| m.from == 9).collect();
        assert_eq!(mine.len(), 2);
        assert!(mine.iter().any(|m| m.kind == proto::PING_HERE && m.at.x == 2.0));
        assert_eq!(last_waypoint().map(|m| m.at.x), Some(3.0));
        assert_eq!(marker_text(&mine[0], 12.4), format!("Ann's {}  12 m", if mine[0].kind == proto::PING_HERE { "ping" } else { "waypoint" }));
    }
}
