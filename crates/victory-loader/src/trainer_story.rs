//! OdysseyVI 1.1.3B53: the story characters and the crowd.
//!
//! - **Relationship and criminal status** (GHST Trainer's port of VIper's `story` rows,
//!   <https://github.com/yrndeen/ghst-trainer>, GPL-3.0): Jason and Lucia's relationship tier (1-4) and their
//!   criminal profile (Psycho, Violent, Hardened, Professional), pinned: set again every two seconds, as VIper
//!   does, until put back to "the story".
//! - **Freeze everyone and riot** (Kerosene's World page, <https://github.com/ACDevkit/Kerosene>, MIT): the
//!   people and vehicles within 80 m held still (rescanned each second, let go when switched off); and a riot,
//!   where the people within 60 m are armed (the game's cheat loadouts) and set on each other every two
//!   seconds, this player too when asked.
//! - **Wardrobe** (Kerosene's, experimental): the story character's clothing, hair and cosmetics are items in
//!   their inventory (character item, wardrobe item, then each owned piece with a "worn" flag). Reading that
//!   tree tells what they own and wear; the inventory's equip command puts a piece on or takes it off. The look
//!   changes once the character is made again, so after each change the story outfit (a mission's) is cleared
//!   and the character is despawned and spawned again where the player was, as Kerosene does.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use super::super::super::wardrobe as catalog;
use super::{
    Thing, b, call, cells, delete, exists, f, heading, i, int, is, load_model, log, make_person, me, model_done, place_like,
    position, seat_of, set, take_control, v3, vehicle_of, wait_ms, with, yes,
};

mod cmd {
    // Relationship and criminal status (VIper's `story`, as GHST calls them).
    pub const GET_RELATIONSHIP: u64 = 0x079C_C8AC_D422_F8FD; // () -> tier 0..3
    pub const SET_RELATIONSHIP: u64 = 0x3F29_BC09_7139_E9E0; // (tier)
    pub const RELATIONSHIP_BROKEN: u64 = 0xD91F_18C8_268D_CF73; // () -> bool
    pub const RELATIONSHIP_LOCKED: u64 = 0x7FDE_211B_F54D_8DD8; // () -> bool
    pub const TEMPERAMENT_TIER: u64 = 0x6FD0_83FF_CF8D_1155; // (character) -> tier
    pub const TEMPERAMENT_SCORE: u64 = 0xDBC5_FD94_E329_B1B7; // (character) -> float
    pub const SET_TEMPERAMENT_SCORE: u64 = 0x4FA3_A918_D3A6_2600; // (character, float)
    pub const SET_IRREDEEMABLE: u64 = 0xB99B_A0E3_611E_FFBB; // (character, int)
    // The crowd.
    pub const COMBAT: u64 = 0xF845_3B7B_0E99_1B7B; // (person, target, hash, int, int, int)
    pub const BLOCK_EVENTS: u64 = 0x9268_240B_6075_56B2; // (person, bool)
    // The wardrobe (Kerosene's, from ScriptHook VI's NativeDB names).
    pub const INVENTORY_OF: u64 = 0x5C09_919C_EC2D_CB5D; // (person) -> inventory
    pub const GUID_FROM_ITEM: u64 = 0xE7A3_7576_7792_02C1; // (inventory, &parent, item, slot, &out) -> bool
    pub const ITEM: u64 = 0x3B54_6F76_68FF_1710; // (inventory, &guid, &record, bool) -> bool
    pub const CHILD: u64 = 0xD4C7_C4BB_3265_B7A0; // (inventory, &guid, index, &record) -> bool
    pub const EQUIP: u64 = 0x7AD8_9F2F_8CBC_EE1D; // (inventory, &guid, bool, reason) -> int
    pub const CHARACTER_OF: u64 = 0xE14D_40F7_F7B2_B95D; // (person) -> persistent character hash
    pub const STORY_OUTFIT: u64 = 0x8213_FCAC_2369_AA2B; // (character) -> outfit
    pub const SET_STORY_OUTFIT: u64 = 0x12E2_F421_D207_632D; // (character, outfit)
    pub const MAKE_CHARACTER: u64 = 0x9A7C_26AE_B089_1C98; // (character) -> persistent character
    pub const CHARACTER_VALID: u64 = 0x6ECC_AA0C_7FF2_0C03; // (persistent character) -> bool
    pub const CHARACTER_PERSON: u64 = 0x9351_E011_CE38_F58E; // (persistent character) -> person
    pub const DESPAWN_CHARACTER: u64 = 0x093C_2D78_84DF_B077; // (persistent character)
    pub const SPAWN_CHARACTER: u64 = 0x8866_8B8D_F352_3C56; // (persistent character) -> person
    pub const READY_TO_SHOW: u64 = 0x2730_14C3_5F43_7051; // (person) -> bool

    pub const ALL: [u64; 25] = [
        GET_RELATIONSHIP,
        SET_RELATIONSHIP,
        RELATIONSHIP_BROKEN,
        RELATIONSHIP_LOCKED,
        TEMPERAMENT_TIER,
        TEMPERAMENT_SCORE,
        SET_TEMPERAMENT_SCORE,
        SET_IRREDEEMABLE,
        COMBAT,
        BLOCK_EVENTS,
        INVENTORY_OF,
        GUID_FROM_ITEM,
        ITEM,
        CHILD,
        EQUIP,
        CHARACTER_OF,
        STORY_OUTFIT,
        SET_STORY_OUTFIT,
        MAKE_CHARACTER,
        CHARACTER_VALID,
        CHARACTER_PERSON,
        DESPAWN_CHARACTER,
        SPAWN_CHARACTER,
        READY_TO_SHOW,
        // (The cheat loadouts' command is the people module's WEAPON_SET.)
        0x338D_A2FB_7665_FB50,
    ];
}

/// Every command number here (for the hook's check).
pub(crate) fn ids() -> &'static [u64] {
    &cmd::ALL
}

/// Jason's and Lucia's persistent character hashes.
const JASON: u32 = 0x072B_3FF4;
const LUCIA: u32 = 0xD058_819F;
/// Other spellings the game may use for them (GHST tries both).
const CHARACTERS: [[u32; 2]; 2] = [[JASON, 0x257E_5BAC], [LUCIA, 0x2FE5_AF54]];
/// What the temperament tier says when the character isn't there.
const NOT_FOUND: u32 = 6;

// ---------------------------------------------------------------------------------------------------------
// Relationship and criminal status.

pub(crate) const RELATIONSHIP: [&str; 5] = ["The story's", "1/4 Running on empty", "2/4 Not so hot", "3/4 Crazy in love", "4/4 Hot together"];
pub(crate) const CRIMINAL: [&str; 5] = ["The story's", "1/4 Psycho", "2/4 Violent", "3/4 Hardened", "4/4 Professional"];
/// The game's temperament tier for each criminal profile (VIper's).
const CRIMINAL_TIER: [u32; 4] = [2, 4, 5, 7];

static REL_PIN: AtomicU8 = AtomicU8::new(0);
static CRIM_PIN: AtomicU8 = AtomicU8::new(0);
static PIN_SAID: Mutex<(u8, u8)> = Mutex::new((0, 0));

pub(crate) fn relationship() -> &'static str {
    RELATIONSHIP[usize::from(REL_PIN.load(Ordering::Relaxed)) % RELATIONSHIP.len()]
}

pub(crate) fn criminal() -> &'static str {
    CRIMINAL[usize::from(CRIM_PIN.load(Ordering::Relaxed)) % CRIMINAL.len()]
}

pub(crate) fn next_relationship() -> &'static str {
    let n = (REL_PIN.load(Ordering::Relaxed) + 1) % RELATIONSHIP.len() as u8;
    REL_PIN.store(n, Ordering::Relaxed);
    *PIN_SAID.lock().unwrap_or_else(|e| e.into_inner()) = (0, 0);
    relationship()
}

pub(crate) fn next_criminal() -> &'static str {
    let n = (CRIM_PIN.load(Ordering::Relaxed) + 1) % CRIMINAL.len() as u8;
    CRIM_PIN.store(n, Ordering::Relaxed);
    *PIN_SAID.lock().unwrap_or_else(|e| e.into_inner()) = (0, 0);
    criminal()
}

fn apply_relationship(level: u8) -> Result<(), String> {
    let tier = i32::from(level) - 1;
    call(cmd::SET_RELATIONSHIP, &[i(tier)]);
    if int(call(cmd::GET_RELATIONSHIP, &[])) == tier {
        return Ok(());
    }
    if yes(call(cmd::RELATIONSHIP_LOCKED, &[])) || yes(call(cmd::RELATIONSHIP_BROKEN, &[])) {
        Err("the story has locked their relationship just now".into())
    } else {
        Err("the game didn't take it".into())
    }
}

fn tier_of(character: u32) -> u32 {
    call(cmd::TEMPERAMENT_TIER, &[u64::from(character)])[0] as u32
}

fn set_score(character: u32, score: f32) {
    call(cmd::SET_TEMPERAMENT_SCORE, &[u64::from(character), f(score)]);
}

/// A temperament score that gives `want` (VIper's search: the ends for the outer tiers, halving for the middle).
fn apply_criminal_to(character: u32, want: u32) -> Option<bool> {
    let now = tier_of(character);
    if now == NOT_FOUND {
        return None;
    }
    call(cmd::SET_IRREDEEMABLE, &[u64::from(character), i(0)]);
    if now == want {
        return Some(true);
    }
    let original = super::super::float(call(cmd::TEMPERAMENT_SCORE, &[u64::from(character)]));
    let try_score = |s: f32| {
        set_score(character, s);
        tier_of(character) == want
    };
    let done = if want == CRIMINAL_TIER[0] {
        try_score(-100.0) || try_score(-1000.0)
    } else if want == CRIMINAL_TIER[3] {
        try_score(100.0) || try_score(1000.0)
    } else {
        // The lowest score of the tier, then the highest, then the middle of the two.
        let (mut lo, mut hi) = (-1000.0f32, 1000.0f32);
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            set_score(character, mid);
            if tier_of(character) < want {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let bottom = hi;
        let (mut lo, mut hi) = (bottom, 1000.0f32);
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            set_score(character, mid);
            if tier_of(character) <= want {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        try_score(0.5 * (bottom + lo))
    };
    if !done && original.is_finite() {
        set_score(character, original);
    }
    Some(done)
}

fn apply_criminal(level: u8) -> Result<(), String> {
    let want = CRIMINAL_TIER[usize::from(level - 1)];
    let mut found = 0;
    for names in CHARACTERS {
        for character in names {
            match apply_criminal_to(character, want) {
                Some(true) => {
                    found += 1;
                    break;
                }
                Some(false) => return Err("the game didn't take it".into()),
                None => {}
            }
        }
    }
    if found == 0 { Err("Jason and Lucia's profiles weren't found".into()) } else { Ok(()) }
}

/// Every two seconds, the pinned statuses set again; the first result of each pin in the menu's status line.
fn pins_frame(now: Instant) {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let (rel, crim) = (REL_PIN.load(Ordering::Relaxed), CRIM_PIN.load(Ordering::Relaxed));
    if rel == 0 && crim == 0 {
        return;
    }
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    if next.is_some_and(|t| now < t) {
        return;
    }
    *next = Some(now + Duration::from_secs(2));
    let mut said = PIN_SAID.lock().unwrap_or_else(|e| e.into_inner());
    if rel > 0 {
        let r = apply_relationship(rel);
        if said.0 != rel {
            said.0 = rel;
            let line = match r {
                Ok(()) => format!("Relationship: {}", RELATIONSHIP[usize::from(rel)]),
                Err(why) => format!("Relationship: {why}"),
            };
            log(&format!("story: {line}"));
            super::set_status(&line);
        }
    }
    if crim > 0 {
        let r = apply_criminal(crim);
        if said.1 != crim {
            said.1 = crim;
            let line = match r {
                Ok(()) => format!("Criminal status: {}", CRIMINAL[usize::from(crim)]),
                Err(why) => format!("Criminal status: {why}"),
            };
            log(&format!("story: {line}"));
            super::set_status(&line);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Freeze everyone, and riot.

static FREEZE_ALL: AtomicBool = AtomicBool::new(false);
static RIOT: AtomicBool = AtomicBool::new(false);
static RIOT_ME: AtomicBool = AtomicBool::new(false);
static FROZEN: Mutex<Vec<Thing>> = Mutex::new(Vec::new());
static RIOTERS: Mutex<Vec<Thing>> = Mutex::new(Vec::new());
/// Switched off since last frame: let them go (on the script thread).
static UNFREEZE: AtomicBool = AtomicBool::new(false);
static CALM: AtomicBool = AtomicBool::new(false);

pub(crate) fn freeze_all() -> bool {
    FREEZE_ALL.load(Ordering::Relaxed)
}

pub(crate) fn riot() -> bool {
    RIOT.load(Ordering::Relaxed)
}

pub(crate) fn riot_me() -> bool {
    RIOT_ME.load(Ordering::Relaxed)
}

pub(crate) fn flip_freeze_all() -> bool {
    let on = !FREEZE_ALL.fetch_xor(true, Ordering::Relaxed);
    if !on {
        UNFREEZE.store(true, Ordering::Relaxed);
    }
    on
}

pub(crate) fn flip_riot() -> bool {
    let on = !RIOT.fetch_xor(true, Ordering::Relaxed);
    if !on {
        CALM.store(true, Ordering::Relaxed);
    }
    on
}

pub(crate) fn flip_riot_me() -> bool {
    !RIOT_ME.fetch_xor(true, Ordering::Relaxed)
}

/// The people around `here` within `radius` (not players, story, mission or kept people, nor the dead): the
/// closest person to points on rings around the player (Kerosene's way, when the game's own list isn't read).
fn people_around(me: Thing, radius: f32, max: usize) -> Vec<Thing> {
    let here = position(me);
    let mut out: Vec<Thing> = Vec::new();
    for ring in [0.0f32, 0.35, 0.7] {
        for k in 0..if ring == 0.0 { 1 } else { 8 } {
            if out.len() >= max {
                return out;
            }
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let p = v3(here.x + radius * ring * a.cos(), here.y + radius * ring * a.sin(), here.z);
            let mut found: Thing = [0, 0];
            let [p0, p1] = cells(p);
            let ok = yes(call(super::id::CLOSEST_PERSON, &[p0, p1, f(radius * 0.4), b(true), b(true), found.as_mut_ptr() as u64, 0, 0, 0, 0]));
            if !ok || !exists(found) || found == me || out.contains(&found) {
                continue;
            }
            let person = with(found, &[]);
            if !yes(call(super::id::IS_A_PERSON, &person))
                || yes(call(super::id::IS_A_PLAYER, &person))
                || yes(call(super::id::IS_MISSION_ENTITY, &person))
                || yes(call(super::id::IS_DEAD, &person))
            {
                continue;
            }
            let at = position(found);
            if ((at.x - here.x).powi(2) + (at.y - here.y).powi(2) + (at.z - here.z).powi(2)).sqrt() <= radius {
                out.push(found);
            }
        }
    }
    out
}

/// The vehicles around the player within `radius` (not theirs, nor one a mission keeps).
fn vehicles_around(me: Thing, radius: f32) -> Vec<Thing> {
    let here = position(me);
    let mine = vehicle_of(me);
    let mut out: Vec<Thing> = Vec::new();
    for ring in [0.0f32, 0.35, 0.7] {
        for k in 0..if ring == 0.0 { 1 } else { 8 } {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let [p0, p1] = cells(v3(here.x + radius * ring * a.cos(), here.y + radius * ring * a.sin(), here.z));
            let v = super::super::thing(call(super::id::CLOSEST_VEHICLE, &[p0, p1, f(radius * 0.4), 0, i(70)]));
            if !exists(v) || v == mine || out.contains(&v) || yes(call(super::id::IS_MISSION_ENTITY, &with(v, &[]))) {
                continue;
            }
            out.push(v);
        }
    }
    out
}

/// The cheat loadouts (the names the game's own cheats give), for arming rioters.
const LOADOUTS: [&str; 3] = ["LOADOUT_CHEAT_BASIC_WEAPONS", "LOADOUT_CHEAT_GUNSLINGER_WEAPONS", "LOADOUT_CHEAT_HEAVY_WEAPONS"];

fn crowd_frame(me: Thing, now: Instant) {
    static NEXT_FREEZE: Mutex<Option<Instant>> = Mutex::new(None);
    static NEXT_RIOT: Mutex<Option<Instant>> = Mutex::new(None);
    static PICK: AtomicU8 = AtomicU8::new(0);
    if UNFREEZE.swap(false, Ordering::Relaxed) {
        let all = std::mem::take(&mut *FROZEN.lock().unwrap_or_else(|e| e.into_inner()));
        for t in &all {
            if exists(*t) {
                set(super::super::id::FREEZE, *t, false);
            }
        }
        log(&format!("crowd: {} let go", all.len()));
    }
    if CALM.swap(false, Ordering::Relaxed) {
        let all = std::mem::take(&mut *RIOTERS.lock().unwrap_or_else(|e| e.into_inner()));
        for p in &all {
            if exists(*p) {
                call(cmd::BLOCK_EVENTS, &with(*p, &[b(false)]));
                call(super::id::CLEAR_TASKS, &with(*p, &[b(false), b(false)]));
            }
        }
        log(&format!("crowd: riot over ({} calmed)", all.len()));
    }
    if FREEZE_ALL.load(Ordering::Relaxed) {
        let mut next = NEXT_FREEZE.lock().unwrap_or_else(|e| e.into_inner());
        if next.is_none_or(|t| now >= t) {
            *next = Some(now + Duration::from_secs(1));
            let mut frozen = FROZEN.lock().unwrap_or_else(|e| e.into_inner());
            frozen.retain(|t| exists(*t));
            let people = people_around(me, 80.0, 48).into_iter().filter(|p| !is(vehicle_of(*p)));
            for t in people.chain(vehicles_around(me, 80.0)) {
                if !frozen.contains(&t) && frozen.len() < 256 {
                    set(super::super::id::FREEZE, t, true);
                    frozen.push(t);
                }
            }
        }
    }
    if RIOT.load(Ordering::Relaxed) {
        let mut next = NEXT_RIOT.lock().unwrap_or_else(|e| e.into_inner());
        if next.is_none_or(|t| now >= t) {
            *next = Some(now + Duration::from_secs(2));
            let crowd = people_around(me, 60.0, 24);
            let mut rioters = RIOTERS.lock().unwrap_or_else(|e| e.into_inner());
            rioters.retain(|p| exists(*p));
            for (n, &p) in crowd.iter().enumerate() {
                if !rioters.contains(&p) && rioters.len() < 64 {
                    let set_name = LOADOUTS[n % LOADOUTS.len()];
                    call(super::id::WEAPON_SET, &with(p, &[u64::from(super::super::joaat(set_name)), u64::from(super::super::joaat("loadout"))]));
                    call(cmd::BLOCK_EVENTS, &with(p, &[b(true)]));
                    rioters.push(p);
                }
                // A target: this player now and then (when asked), else someone else in the crowd.
                let k = PICK.fetch_add(1, Ordering::Relaxed);
                let target = if RIOT_ME.load(Ordering::Relaxed) && k % 4 == 0 {
                    me
                } else if crowd.len() > 1 {
                    crowd[(n + 1 + usize::from(k) % (crowd.len() - 1)) % crowd.len()]
                } else {
                    continue;
                };
                if target != p {
                    call(cmd::COMBAT, &[p[0], p[1], target[0], target[1], 0, 0, 0, 0]);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// The wardrobe.

/// The character item, the wardrobe item and its slot, and the body items (Kerosene's).
const CHARACTER_ITEM: u32 = 0x4F31_C2D3;
const WARDROBE_ITEM: u32 = 0x350B_CC77;
const WARDROBE_SLOT: u32 = 0x3DAB_BFA7;
const BODY_MALE: u32 = 0x28B9_713F;
const BODY_FEMALE: u32 = 0xF318_83A7;

/// One owned piece: its item, whether it's worn, and its id in the inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub item: u32,
    pub worn: bool,
    guid: [u64; 2],
}

/// What was last read of the wardrobe.
#[derive(Clone, Debug, Default)]
pub(crate) struct Wardrobe {
    /// Jason (true) or Lucia.
    pub jason: bool,
    pub pieces: Vec<Piece>,
    inventory: i32,
    /// Why it couldn't be read, when it couldn't.
    pub why: String,
}

static WARDROBE: Mutex<Option<Wardrobe>> = Mutex::new(None);

/// The wardrobe as last read (None: not yet).
pub(crate) fn wardrobe() -> Option<Wardrobe> {
    WARDROBE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// An inventory record: GUID at +0, item at +0x10, parent GUID at +0x14, slot at +0x24, worn at +0x28, children
/// at +0x38 (Kerosene's).
#[repr(C, align(16))]
struct Record([u8; 128]);

impl Record {
    fn new() -> Record {
        Record([0; 128])
    }
    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.0[at..at + 4].try_into().unwrap_or_default())
    }
    fn guid(&self) -> [u64; 2] {
        [u64::from_le_bytes(self.0[0..8].try_into().unwrap_or_default()), u64::from_le_bytes(self.0[8..16].try_into().unwrap_or_default())]
    }
    fn item(&self) -> u32 {
        self.u32(0x10)
    }
    fn worn(&self) -> bool {
        self.0[0x28] != 0
    }
    fn children(&self) -> u32 {
        self.u32(0x38)
    }
    fn parent(&self) -> Option<[u64; 2]> {
        let p = [self.u32(0x14), self.u32(0x18), self.u32(0x1C), self.u32(0x20)];
        (p != [0; 4]).then(|| [u64::from(p[0]) | u64::from(p[1]) << 32, u64::from(p[2]) | u64::from(p[3]) << 32])
    }
}

#[repr(C, align(16))]
struct Guid([u64; 4]);

fn get_item(inventory: i32, guid: [u64; 2]) -> Option<Record> {
    let g = Guid([guid[0], guid[1], 0, 0]);
    let mut r = Record::new();
    yes(call(cmd::ITEM, &[i(inventory), g.0.as_ptr() as u64, r.0.as_mut_ptr() as u64, b(false)])).then_some(r)
}

fn get_child(inventory: i32, guid: [u64; 2], n: u32) -> Option<Record> {
    let g = Guid([guid[0], guid[1], 0, 0]);
    let mut r = Record::new();
    yes(call(cmd::CHILD, &[i(inventory), g.0.as_ptr() as u64, i(n as i32), r.0.as_mut_ptr() as u64])).then_some(r)
}

/// Whose wardrobe: the story character the player is, or was before becoming someone else.
fn whose(base: Thing) -> bool {
    call(cmd::CHARACTER_OF, &with(base, &[]))[0] as u32 != LUCIA
}

/// The story character's person: the player, or the story character kept while they're someone else.
fn story_person() -> Thing {
    super::original().filter(|o| exists(*o)).unwrap_or_else(me)
}

/// Reads the story character's wardrobe (a job, or the script thread).
fn read() -> Wardrobe {
    let base = story_person();
    let jason = whose(base);
    let mut w = Wardrobe { jason, ..Wardrobe::default() };
    let inventory = int(call(cmd::INVENTORY_OF, &with(base, &[])));
    w.inventory = inventory;
    if inventory == -1 {
        w.why = "only Jason and Lucia have a wardrobe".into();
        return w;
    }
    // Any wardrobe, then up to the inventory's root.
    let zero = Guid([0; 4]);
    let mut found = Guid([0; 4]);
    let any = call(
        cmd::GUID_FROM_ITEM,
        &[i(inventory), zero.0.as_ptr() as u64, u64::from(WARDROBE_ITEM), u64::from(WARDROBE_SLOT), found.0.as_mut_ptr() as u64],
    );
    if !yes(any) {
        w.why = "no wardrobe in this character's inventory".into();
        return w;
    }
    let mut root = [found.0[0], found.0[1]];
    for _ in 0..8 {
        match get_item(inventory, root).and_then(|r| r.parent()) {
            Some(up) => root = up,
            None => break,
        }
    }
    let Some(top) = get_item(inventory, root) else {
        w.why = "the inventory couldn't be read".into();
        return w;
    };
    // Each character's wardrobe under the root; the one with this character's body.
    let mut all: Vec<(Option<bool>, Vec<Piece>)> = Vec::new();
    for c in 0..top.children().min(64) {
        let Some(ch) = get_child(inventory, root, c).filter(|r| r.item() == CHARACTER_ITEM) else { continue };
        for k in 0..ch.children().min(256) {
            let Some(wr) = get_child(inventory, ch.guid(), k).filter(|r| r.item() == WARDROBE_ITEM) else { continue };
            let mut male = None;
            let mut pieces = Vec::new();
            for n in 0..wr.children().min(8192) {
                let Some(e) = get_child(inventory, wr.guid(), n) else { continue };
                match e.item() {
                    BODY_MALE => male = Some(true),
                    BODY_FEMALE => male = Some(false),
                    _ => {}
                }
                pieces.push(Piece { item: e.item(), worn: e.worn(), guid: e.guid() });
            }
            all.push((male, pieces));
        }
    }
    if all.is_empty() {
        w.why = "no character wardrobe was found".into();
        return w;
    }
    let pick = all.iter().position(|(male, _)| *male == Some(jason)).unwrap_or(0);
    w.pieces = all.swap_remove(pick).1;
    w
}

fn store(w: Wardrobe) {
    *WARDROBE.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
}

fn equip(inventory: i32, guid: [u64; 2], on: bool) {
    let g = Guid([guid[0], guid[1], 0, 0]);
    call(cmd::EQUIP, &[i(inventory), g.0.as_ptr() as u64, b(on), 0]);
}

/// A catalog item: its name (with its colour), category and who it's for.
pub(crate) fn item_info(item: u32) -> Option<(String, usize)> {
    // The catalog is in category order: an index by item id, made once.
    static BY_ID: std::sync::OnceLock<Vec<(u32, u16)>> = std::sync::OnceLock::new();
    let index = BY_ID.get_or_init(|| {
        let mut v: Vec<(u32, u16)> = catalog::ITEMS.iter().enumerate().map(|(n, e)| (e.0, n as u16)).collect();
        v.sort_unstable();
        v
    });
    let at = usize::from(index[index.binary_search_by_key(&item, |e| e.0).ok()?].1);
    let (_, cat, name, variant, _) = catalog::ITEMS[at];
    let mut text = catalog::TEXT.get(usize::from(name)).copied().unwrap_or("").to_string();
    if text.is_empty() {
        text = format!("Item {item:08X}");
    }
    let colour = catalog::TEXT.get(usize::from(variant)).copied().unwrap_or("");
    if !colour.is_empty() {
        text = format!("{text} ({colour})");
    }
    Some((text, usize::from(cat)))
}

/// The look made again: the mission outfit that would hide the change dropped, and the story character
/// despawned and spawned again where the player is (control moved to a stand-in meanwhile). Whether it did.
fn rebuild(jason: bool) -> bool {
    let character = if jason { JASON } else { LUCIA };
    // A mission's outfit, kept so "back to the story outfit" can put it back.
    let outfit = call(cmd::STORY_OUTFIT, &[u64::from(character)])[0] as u32;
    if outfit != 0 {
        let mut kept = STORY_OUTFIT.lock().unwrap_or_else(|e| e.into_inner());
        if (*kept).is_none_or(|(c, _)| c != character) {
            *kept = Some((character, outfit));
        }
        call(cmd::SET_STORY_OUTFIT, &[u64::from(character), 0]);
    }
    respawn(character)
}

/// The story outfit dropped by the first change (the character, the outfit).
static STORY_OUTFIT: Mutex<Option<(u32, u32)>> = Mutex::new(None);

fn respawn(character: u32) -> bool {
    let pc: Thing = super::super::thing(call(cmd::MAKE_CHARACTER, &[u64::from(character)]));
    if !is(pc) || !yes(call(cmd::CHARACTER_VALID, &with(pc, &[]))) {
        log("wardrobe: the story character wasn't found to make again");
        return false;
    }
    let old: Thing = super::super::thing(call(cmd::CHARACTER_PERSON, &with(pc, &[])));
    let cur = me();
    let playing = exists(old) && old == cur;
    if !playing {
        // Someone else is being played (a change of model): only the kept story character is made again.
        log("wardrobe: not playing the story character; their look changes when you go back to them");
        return false;
    }
    let (at, facing) = (position(cur), heading(cur));
    let vehicle = vehicle_of(cur);
    let seat = seat_of(cur, vehicle);
    let health = int(call(super::id::HEALTH, &with(cur, &[])));
    // A stand-in of the same model takes control while the character is made again.
    let model = call(super::super::id::MODEL, &with(cur, &[]))[0];
    load_model(model, 8000);
    let stand_in = make_person(model, v3(at.x, at.y, at.z + 0.5), facing);
    model_done(model);
    let Ok(temp) = stand_in.map_err(|why| log(&format!("wardrobe: no stand-in: {why}"))) else { return false };
    call(super::id::KEEP, &with(temp, &[b(true), b(true)]));
    if !take_control(temp) {
        delete(temp);
        log("wardrobe: control didn't move to the stand-in");
        return false;
    }
    call(cmd::DESPAWN_CHARACTER, &with(pc, &[]));
    let mut gone = false;
    for _ in 0..40 {
        if !exists(super::super::thing(call(cmd::CHARACTER_PERSON, &with(pc, &[])))) {
            gone = true;
            break;
        }
        wait_ms(50);
    }
    if !gone {
        log("wardrobe: the story character didn't despawn");
        let back = exists(old) && take_control(old);
        if back {
            delete(temp);
        } else {
            place_like(temp, at, facing, vehicle, seat);
            set(super::super::id::VISIBLE, temp, true);
        }
        return false;
    }
    call(cmd::SPAWN_CHARACTER, &with(pc, &[]));
    let mut np: Thing = [0, 0];
    for _ in 0..60 {
        np = super::super::thing(call(cmd::CHARACTER_PERSON, &with(pc, &[])));
        if exists(np) {
            break;
        }
        wait_ms(50);
    }
    if !exists(np) || !take_control(np) {
        log("wardrobe: the story character didn't come back; you're a stand-in of them (reload your save)");
        place_like(temp, at, facing, vehicle, seat);
        set(super::super::id::VISIBLE, temp, true);
        return false;
    }
    set(super::super::id::VISIBLE, np, true);
    place_like(np, at, facing, vehicle, seat);
    if health > 0 {
        let max = int(call(super::id::MAX_HEALTH, &with(np, &[b(false)])));
        call(super::super::id::SET_HEALTH, &with(np, &[i(health.max(max)), 0, 0, b(false), b(false)]));
    }
    delete(temp);
    for _ in 0..40 {
        if yes(call(cmd::READY_TO_SHOW, &with(np, &[]))) {
            break;
        }
        wait_ms(50);
    }
    true
}

/// The job that reads the wardrobe.
pub(crate) fn read_job() -> String {
    let w = read();
    let line = if w.why.is_empty() {
        format!("{}'s wardrobe: {} pieces, {} worn", if w.jason { "Jason" } else { "Lucia" }, w.pieces.len(), w.pieces.iter().filter(|p| p.worn).count())
    } else {
        format!("Wardrobe: {}", w.why)
    };
    store(w);
    line
}

/// The job that puts a piece on (taking off the others of its category) or takes it off, then shows it.
pub(crate) fn wear_job(item: u32, on: bool) -> String {
    let w = read();
    if !w.why.is_empty() {
        let why = format!("Wardrobe: {}", w.why);
        store(w);
        return why;
    }
    let name = item_info(item).map_or_else(|| format!("{item:08X}"), |i| i.0);
    let Some(piece) = w.pieces.iter().find(|p| p.item == item).copied() else {
        store(w);
        return format!("{name} isn't in the wardrobe");
    };
    if on {
        let cat = item_info(item).map(|i| i.1);
        for p in w.pieces.iter().filter(|p| p.worn && p.item != item) {
            if cat.is_some() && item_info(p.item).map(|i| i.1) == cat {
                equip(w.inventory, p.guid, false);
            }
        }
        equip(w.inventory, piece.guid, true);
    } else {
        equip(w.inventory, piece.guid, false);
    }
    wait_ms(150);
    let shown = rebuild(w.jason);
    let after = read();
    let now = after.pieces.iter().any(|p| p.item == item && p.worn);
    store(after);
    log(&format!("wardrobe: {name} {} -> worn {now}, shown again {shown}", if on { "on" } else { "off" }));
    match (on, now, shown) {
        (true, true, true) => format!("Wearing {name}"),
        (false, false, true) => format!("Took off {name}"),
        (_, _, false) => format!("{name}: changed in the wardrobe; the look shows once the character is made again (a save's reload)"),
        (true, false, _) => format!("The game didn't put on {name}"),
        (false, true, _) => format!("{name} stays on (that slot can't be empty)"),
    }
}

/// The job that takes off every clothing and cosmetic piece (the body stays).
pub(crate) fn take_off_all_job() -> String {
    let w = read();
    if !w.why.is_empty() {
        let why = format!("Wardrobe: {}", w.why);
        store(w);
        return why;
    }
    let mut n = 0;
    for p in w.pieces.iter().filter(|p| p.worn && item_info(p.item).is_some()) {
        equip(w.inventory, p.guid, false);
        n += 1;
    }
    wait_ms(150);
    let shown = rebuild(w.jason);
    let after = read();
    let still = after.pieces.iter().filter(|p| p.worn && item_info(p.item).is_some()).count();
    store(after);
    if shown { format!("{n} taken off, {still} still on") } else { format!("{n} taken off in the wardrobe; the look shows after a reload") }
}

/// Saved outfits: `wardrobe-outfits.txt` in the trainer's folder, a line each: "jason 1 ITEM,ITEM,...".
fn outfits_file() -> std::path::PathBuf {
    super::super::out_dir().join("wardrobe-outfits.txt")
}

pub(crate) fn outfit_line(who: &str, slot: u8, items: &[u32]) -> String {
    format!("{who} {slot} {}", items.iter().map(|i| format!("{i:08X}")).collect::<Vec<_>>().join(","))
}

/// The saved outfit of a character (`jason`/`lucia`) in a slot (0 is the one worn when first saved).
pub(crate) fn parse_outfit(text: &str, who: &str, slot: u8) -> Option<Vec<u32>> {
    text.lines().rev().find_map(|l| {
        let mut parts = l.split_whitespace();
        (parts.next() == Some(who) && parts.next().and_then(|s| s.parse::<u8>().ok()) == Some(slot))
            .then(|| parts.next().unwrap_or("").split(',').filter_map(|h| u32::from_str_radix(h, 16).ok()).collect())
    })
}

/// Which outfit slots are saved, for the menu (index 0 the first look).
pub(crate) fn saved_outfits(jason: bool) -> [bool; 4] {
    let text = std::fs::read_to_string(outfits_file()).unwrap_or_default();
    let who = if jason { "jason" } else { "lucia" };
    std::array::from_fn(|s| parse_outfit(&text, who, s as u8).is_some())
}

fn save_outfit_line(line: &str) -> Result<(), String> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(outfits_file()).map_err(|e| e.to_string())?;
    writeln!(f, "{line}").map_err(|e| e.to_string())
}

/// The job that saves what's worn as outfit `slot` (1-3); the first save also keeps the look as slot 0.
pub(crate) fn save_outfit_job(slot: u8) -> String {
    let w = read();
    if !w.why.is_empty() {
        let why = format!("Wardrobe: {}", w.why);
        store(w);
        return why;
    }
    let who = if w.jason { "jason" } else { "lucia" };
    let worn: Vec<u32> = w.pieces.iter().filter(|p| p.worn && item_info(p.item).is_some()).map(|p| p.item).collect();
    let first = !saved_outfits(w.jason)[0];
    let mut result = save_outfit_line(&outfit_line(who, slot, &worn));
    if first && result.is_ok() {
        result = save_outfit_line(&outfit_line(who, 0, &worn));
    }
    store(w);
    match result {
        Ok(()) => format!("Saved as outfit {slot} ({} pieces)", worn.len()),
        Err(e) => format!("wardrobe-outfits.txt: {e}"),
    }
}

/// The job that changes into a saved outfit.
pub(crate) fn wear_outfit_job(slot: u8) -> String {
    let w = read();
    if !w.why.is_empty() {
        let why = format!("Wardrobe: {}", w.why);
        store(w);
        return why;
    }
    let who = if w.jason { "jason" } else { "lucia" };
    let text = std::fs::read_to_string(outfits_file()).unwrap_or_default();
    let Some(want) = parse_outfit(&text, who, slot) else {
        store(w);
        return if slot == 0 { "No first look saved yet".into() } else { format!("Outfit {slot} isn't saved yet") };
    };
    let mut n = 0;
    for p in w.pieces.iter().filter(|p| p.worn && !want.contains(&p.item) && item_info(p.item).is_some()) {
        equip(w.inventory, p.guid, false);
        n += 1;
    }
    for p in w.pieces.iter().filter(|p| !p.worn && want.contains(&p.item)) {
        equip(w.inventory, p.guid, true);
        n += 1;
    }
    wait_ms(150);
    let shown = rebuild(w.jason);
    store(read());
    if shown { format!("Changed into outfit {slot} ({n} pieces changed)") } else { format!("Outfit {slot} set in the wardrobe; it shows after a reload") }
}

/// The job that puts back the mission outfit the first change dropped.
pub(crate) fn story_outfit_job() -> String {
    let kept = *STORY_OUTFIT.lock().unwrap_or_else(|e| e.into_inner());
    let Some((character, outfit)) = kept else { return "No story outfit was dropped".into() };
    call(cmd::SET_STORY_OUTFIT, &[u64::from(character), u64::from(outfit)]);
    if respawn(character) {
        *STORY_OUTFIT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        "Back in the story outfit".into()
    } else {
        "The story outfit is set; it shows after a reload".into()
    }
}

// ---------------------------------------------------------------------------------------------------------

/// Each script frame (not a job).
pub(crate) fn frame(me: Thing) {
    let now = Instant::now();
    pins_frame(now);
    crowd_frame(me, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outfits_are_written_and_read_back_the_latest_first() {
        let text = [outfit_line("jason", 1, &[0x1234_5678, 0xABCD_EF01]), outfit_line("lucia", 1, &[1]), outfit_line("jason", 1, &[2, 3])].join("\n");
        assert_eq!(parse_outfit(&text, "jason", 1), Some(vec![2, 3]));
        assert_eq!(parse_outfit(&text, "lucia", 1), Some(vec![1]));
        assert_eq!(parse_outfit(&text, "jason", 2), None);
        assert_eq!(outfit_line("lucia", 0, &[0xA]), "lucia 0 0000000A");
        assert_eq!(parse_outfit("jason 3 ", "jason", 3), Some(Vec::new()));
    }

    #[test]
    fn the_catalog_names_items_with_their_colour() {
        assert!(catalog::ITEMS.len() > 6000);
        let (id, cat, name, variant, _) = *catalog::ITEMS.iter().find(|e| e.3 != 0 && e.2 != 0).unwrap();
        let (text, c) = item_info(id).unwrap();
        assert_eq!(c, usize::from(cat));
        assert!(text.starts_with(catalog::TEXT[usize::from(name)]) && text.contains(catalog::TEXT[usize::from(variant)]));
        assert!(catalog::ITEMS.iter().all(|e| usize::from(e.1) < catalog::CATEGORIES.len()));
        assert_eq!(item_info(0xDEAD_BEEF), None);
    }

    #[test]
    fn statuses_cycle_back_to_the_story() {
        for _ in 0..RELATIONSHIP.len() {
            next_relationship();
        }
        assert_eq!(relationship(), RELATIONSHIP[0]);
        assert_eq!(next_criminal(), CRIMINAL[1]);
        for _ in 1..CRIMINAL.len() {
            next_criminal();
        }
        assert_eq!(criminal(), CRIMINAL[0]);
    }
}
