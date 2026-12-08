//! OdysseyVI 1.1.3B43: the trainer's features that run inside the game's own scripts.
//!
//! The game's scripts call one command, "the player's character", on almost every frame. Its code is
//! routed through a small stub (as the recorder routes every command, 1.1.3B39) to [`script_call`]. Once a
//! game frame, on one script thread chosen by watching which one calls it most (ViceHook's way), the
//! trainer runs its own commands there: what the menu asked for, and what the switches hold on. Many of
//! the game's character settings are kept per script thread, so they are always set from the same one.
//!
//! What each feature does, and the commands and arguments it takes, follow ViceMenu, the menu of
//! ViceHook (<https://github.com/0x000NULL/vicehook>, MIT): its `menu/menu.cpp`. The commands' numbers and
//! argument layouts are from its NativeDB (`sdk/inc/natives.h`, CC BY 4.0), and every one was checked
//! against the 1.0.2.1 executable's own code (that it is there and reads the arguments given here).
//! Arguments go in 8-byte cells: a character or vehicle takes two (its 16-byte reference), a position two
//! (x and y in the first, z in the second), a whole number or a float the low 4 bytes of one.
//!
//! The commands' own functions start a few bytes before their first check (`cmp dword [rcx+0x10], 0`),
//! where [`super::find_natives`] finds them: [`entries_of`] goes back to each one's start through the
//! image's table of functions (its exception table), as ViceHook does.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{Context, log, out_dir, read_bytes, read_u32, set_status};

// OdysseyVI 1.1.3B44: making people, becoming them, weapons, bodyguards, animations (jobs over frames).
#[path = "trainer_spawn.rs"]
pub(crate) mod spawn;

/// The switch that turns these features off (`=0`).
pub(super) const ENV: &str = "VICTORY_TRAINER_SCRIPT";

/// Whether this run wants them (on unless `VICTORY_TRAINER_SCRIPT=0`).
pub(super) fn wanted() -> bool {
    std::env::var_os(ENV).is_none_or(|v| v != "0")
}

/// The commands used, by their 64-bit numbers.
mod id {
    pub const PLAYER_CHARACTER: u64 = 0x6471_F11F_F69D_8A77; // () -> character
    pub const FRAME_COUNT: u64 = 0x030E_FF3E_8820_56A7; // () -> int
    pub const THIS_THREAD: u64 = 0x9410_969F_AAAD_A3CB; // () -> int
    pub const VEHICLE_IN_USE: u64 = 0xE5D1_5782_9F6B_52FE; // (character, bool) -> vehicle
    pub const SET_POSITION: u64 = 0xF9F5_FD94_F97B_C258; // (entity, position, bool x4, float)
    pub const GROUND_HEIGHT: u64 = 0x9CE6_1954_D5D6_3565; // (position, *float, *vector) -> bool
    pub const POSITION: u64 = 0x6C66_0BB2_5792_A0F9; // (entity, bool) -> position
    pub const CLOSEST_VEHICLE: u64 = 0xC9BA_E7E4_AD0B_A2FC; // (position, float, model, int) -> vehicle
    pub const INTO_VEHICLE: u64 = 0x61E3_F9C2_08A4_F29D; // (character, vehicle, seat)
    pub const OTHER_CHARACTER: u64 = 0xDA47_D31E_9BE2_9968; // () -> character
    pub const OFFSET_IN_WORLD: u64 = 0x4F1E_D7B7_E766_0CD7; // (entity, offset) -> position
    pub const WAYPOINT_SET: u64 = 0x3954_A11B_DFD4_E440; // () -> bool
    pub const WAYPOINT: u64 = 0x3C08_78C4_D64C_F2F8; // () -> position
    pub const LOAD_GROUND_AT: u64 = 0x9D5F_CC36_F5C8_DF0E; // (position)
    pub const FORWARD: u64 = 0xA44F_6468_DBED_263F; // (entity) -> vector
    pub const SET_VELOCITY: u64 = 0x9169_2E90_E366_4484; // (entity, vector)
    pub const IS_JUMPING: u64 = 0xFF5F_4068_3125_43A6; // (character) -> bool
    pub const MODEL: u64 = 0x6DEF_2C9A_2589_560C; // (entity) -> model key
    pub const INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9; // (entity, bool)
    pub const CAN_BE_HURT: u64 = 0x46F1_79E0_F2F9_2ADD; // (entity, bool)
    pub const POLICE_IGNORE: u64 = 0x3CDC_5451_252F_7504; // (character, bool)
    pub const EVERYONE_IGNORE: u64 = 0x76DA_47AD_CB9C_F589; // (character, bool)
    pub const CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F; // (character, bool)
    pub const VISIBLE: u64 = 0x37B2_7ED0_E86B_4B03; // (entity, bool)
    pub const RESTORE_STAMINA: u64 = 0x7640_5DE0_98A9_7F2F; // (character, float)
    pub const MOVE_RATE: u64 = 0x5AF5_C62E_F7A4_07F0; // (character, float)
    pub const FREEZE: u64 = 0x294E_68AB_8261_0485; // (entity, bool)
    pub const COLLISION: u64 = 0xF6BA_C473_0990_7DF6; // (entity, bool, bool, bool)
    pub const CAMERA_POSITION: u64 = 0xF467_A691_A6AC_DFDF; // () -> position
    pub const FRAME_TIME: u64 = 0xEB31_C3C7_A18D_FDD6; // () -> float
    pub const ENDLESS_CLIP: u64 = 0x4943_58BE_0455_E1F9; // (character, bool)
    pub const IS_SHOOTING: u64 = 0x32F8_0E5E_CB9E_97D7; // (character) -> bool
    pub const AIMED_AT: u64 = 0xF47C_F152_597E_83EE; // (player, *entity) -> bool
    pub const PLAYER_NUMBER: u64 = 0x26A8_372B_B81C_7A4F; // () -> int
    pub const IS_A_CHARACTER: u64 = 0xD225_B15A_307E_896E; // (entity) -> bool
    pub const SET_HEALTH: u64 = 0x7420_54EA_53D8_9812; // (entity, int, entity, bool, bool)
    pub const EXPLOSION: u64 = 0x6256_DACF_8290_A709; // (position, int, float, bool, bool, float)
    pub const REPAIR: u64 = 0x562E_51A9_867E_ED7D; // (vehicle)
    pub const ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466; // (vehicle, float)
    pub const BODY_HEALTH: u64 = 0x0D73_985F_AA33_551B; // (vehicle, float)
    pub const TANK_HEALTH: u64 = 0x1C41_36B3_954D_6E71; // (vehicle, float)
    pub const DIRT: u64 = 0x116E_A2F5_8A73_CB9F; // (vehicle, float)
    pub const SHOWS_DAMAGE: u64 = 0x17EE_ABE3_B407_ECE5; // (vehicle, bool)
    pub const TYRES_BURST: u64 = 0xCAEF_901A_142F_5B16; // (vehicle, bool)
    pub const POWER: u64 = 0xAD41_E5E7_3182_066B; // (vehicle, float)
    pub const SPEED: u64 = 0x5ACC_207E_0494_5AEF; // (entity) -> float
    pub const FORWARD_SPEED: u64 = 0x60ED_0918_0606_D50B; // (vehicle, float, bool)
    pub const TYRE_FIXED: u64 = 0xE96D_F8FD_94B9_3678; // (vehicle, int)
    pub const ROTATION: u64 = 0x3CD3_4B70_1F63_5079; // (entity, int) -> vector
    pub const SET_ROTATION: u64 = 0x0121_BBE1_6337_CEB2; // (entity, vector, int, bool)
    pub const DOORS_SHUT: u64 = 0xA4EE_0DA5_5B00_329B; // (vehicle, bool)
    pub const DOOR_OPEN: u64 = 0x5B98_DBED_AAF3_1C6D; // (vehicle, int, bool, bool)
    pub const DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595; // (vehicle, int)
    pub const STAYS_ON: u64 = 0xE4B8_83B7_859A_CA96; // (character, int): knocked off a bike or not
    pub const ENGINE_ON: u64 = 0x3465_D187_49B3_05EB; // (vehicle, bool, bool, bool)
    pub const TRAFFIC_AMOUNT: u64 = 0x03D8_4ECC_9F9C_8B14; // (float), this frame
    pub const RANDOM_TRAFFIC_AMOUNT: u64 = 0x6F1E_15F3_E06E_2BBB; // (float), this frame
    pub const PARKED_AMOUNT: u64 = 0xC729_E2B5_0120_5689; // (float), this frame
    pub const PEOPLE_AMOUNT: u64 = 0x20E1_0293_D13A_DD21; // (float), this frame
    pub const SCENARIO_PEOPLE_AMOUNT: u64 = 0x5E3F_C767_85AA_9EBC; // (float), this frame
    pub const RANDOM_POLICE: u64 = 0xFDB2_AC92_EFD1_974D; // (bool)
    pub const RANDOM_TRAINS: u64 = 0x817D_5675_EEA9_3911; // (bool)
    pub const RANDOM_BOATS: u64 = 0xB1C9_2478_0BB2_BB92; // (bool)
    pub const EVERYONE_FLEES: u64 = 0xD0E2_14F5_2A3E_6759; // (character), this frame
    pub const GRAVITY: u64 = 0x469B_4D71_49A5_CD26; // (int)
    pub const CLEAR_AREA: u64 = 0x1588_2A4E_C477_D569; // (position, float, int)
    pub const CLOCK_TIME: u64 = 0x04D2_1127_C5AD_3A60; // (int, int, int, bool)
    pub const CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7; // () -> int
    pub const CLOCK_MINUTES: u64 = 0x47DC_2440_B1E9_DDCE; // () -> int
    pub const GAME_SPEED: u64 = 0xAF7A_B7A9_697D_509F; // (float)
    pub const WEATHER: u64 = 0x01F6_A4A5_A6E8_B0E5; // (name hash, bool, bool, bool, float, bool, bool)
    pub const RAIN: u64 = 0xD97C_F029_E6C2_03FA; // (float)
    pub const WIND: u64 = 0x23FB_5660_2FF3_D27D; // (float)

    /// Every number above, for the check that they are all in the executable.
    pub const ALL: [u64; 73] = [
        PLAYER_CHARACTER, FRAME_COUNT, THIS_THREAD, VEHICLE_IN_USE, SET_POSITION, GROUND_HEIGHT, POSITION,
        CLOSEST_VEHICLE, INTO_VEHICLE, OTHER_CHARACTER, OFFSET_IN_WORLD, WAYPOINT_SET, WAYPOINT, LOAD_GROUND_AT,
        FORWARD, SET_VELOCITY, IS_JUMPING, MODEL, INVINCIBLE, CAN_BE_HURT, POLICE_IGNORE, EVERYONE_IGNORE,
        CAN_RAGDOLL, VISIBLE, RESTORE_STAMINA, MOVE_RATE, FREEZE, COLLISION, CAMERA_POSITION, FRAME_TIME,
        ENDLESS_CLIP, IS_SHOOTING, AIMED_AT, PLAYER_NUMBER, IS_A_CHARACTER, SET_HEALTH, EXPLOSION, REPAIR,
        ENGINE_HEALTH, BODY_HEALTH, TANK_HEALTH, DIRT, SHOWS_DAMAGE, TYRES_BURST, POWER, SPEED, FORWARD_SPEED,
        TYRE_FIXED, ROTATION, SET_ROTATION, DOORS_SHUT, DOOR_OPEN, DOORS_LOCKED, STAYS_ON, ENGINE_ON, TRAFFIC_AMOUNT,
        RANDOM_TRAFFIC_AMOUNT, PARKED_AMOUNT, PEOPLE_AMOUNT, SCENARIO_PEOPLE_AMOUNT, RANDOM_POLICE, RANDOM_TRAINS,
        RANDOM_BOATS, EVERYONE_FLEES, GRAVITY, CLEAR_AREA, CLOCK_TIME, CLOCK_HOURS, CLOCK_MINUTES, GAME_SPEED,
        WEATHER, RAIN, WIND,
    ];
}

// ---------------------------------------------------------------------------------------------------------
// The commands' functions.

/// Each command's function (offset in the image), by its number.
pub(super) static ENTRIES: OnceLock<HashMap<u64, usize>> = OnceLock::new();
/// Where the image is.
static BASE: AtomicUsize = AtomicUsize::new(0);

/// The image's functions (start and end offsets, sorted) from its exception table, as mapped at `base`.
pub(super) fn functions(base: usize) -> Option<Vec<(u32, u32)>> {
    let nt = base + read_u32(base + 0x3C)? as usize;
    if read_u32(nt)? != 0x4550 || read_u32(nt + 24)? & 0xFFFF != 0x20B || read_u32(nt + 24 + 108)? < 4 {
        return None;
    }
    // The fourth data directory (exception) of a 64-bit optional header.
    let (rva, size) = (read_u32(nt + 0xA0)? as usize, read_u32(nt + 0xA4)? as usize);
    if rva == 0 || size < 12 {
        return None;
    }
    let mut raw = vec![0u8; size - size % 12];
    if !read_bytes(base + rva, &mut raw) {
        return None;
    }
    let word = |c: &[u8], i: usize| u32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
    let mut out: Vec<(u32, u32)> = raw.chunks_exact(12).map(|c| (word(c, 0), word(c, 4))).filter(|(b, e)| b < e).collect();
    out.sort_unstable();
    Some(out)
}

/// Each command's function start, from where its first check is (`checks`, offsets): the function that
/// holds the check, when the check is within its first 0x50 bytes (as every command's is).
pub(super) fn entries_of(functions: &[(u32, u32)], checks: &HashMap<u64, usize>) -> HashMap<u64, usize> {
    let mut out = HashMap::with_capacity(checks.len());
    for (&hash, &check) in checks {
        let Ok(check) = u32::try_from(check) else { continue };
        let i = functions.partition_point(|&(begin, _)| begin <= check);
        let Some(&(begin, end)) = i.checked_sub(1).and_then(|i| functions.get(i)) else { continue };
        if check < end && check - begin <= 0x50 {
            out.insert(hash, begin as usize);
        }
    }
    out
}

/// Keeps the functions found, for [`call`] and `call.txt`.
pub(super) fn set_entries(base: usize, entries: HashMap<u64, usize>) {
    BASE.store(base, Ordering::Relaxed);
    let _ = ENTRIES.set(entries);
}

/// A command's function's address.
fn entry(id: u64) -> Option<usize> {
    let base = BASE.load(Ordering::Relaxed);
    ENTRIES.get()?.get(&id).map(|rva| base + rva).filter(|_| base != 0)
}

/// Runs a command with `args` (cells), as the game's scripts do: what it gives back (4 cells).
fn call(id: u64, args: &[u64]) -> [u64; 4] {
    let Some(at) = entry(id) else { return [0; 4] };
    let mut a = [0u64; 32];
    let n = args.len().min(32);
    a[..n].copy_from_slice(&args[..n]);
    let mut result = [0u64; 8];
    let mut ctx = Context { args: a.as_mut_ptr(), result: result.as_mut_ptr(), count: n as i32, rest: [0; 0xF4] };
    // The room for results, as the game's own calls give it (ViceHook: 4).
    ctx.rest[..4].copy_from_slice(&4i32.to_le_bytes());
    // SAFETY: a command of the game (its function, found by its own code and the image's table of
    // functions), on one of the game's script threads, with the arguments its code reads.
    let f: unsafe extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(at) };
    unsafe { f(&mut ctx) };
    [result[0], result[1], result[2], result[3]]
}

/// A character's or vehicle's reference (two cells); all zero is none.
type Thing = [u64; 2];

fn is(t: Thing) -> bool {
    t != [0, 0]
}

/// A position or direction.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

/// A position's two cells: x and y in the first, z in the second.
pub(super) fn cells(v: V3) -> [u64; 2] {
    [u64::from(v.x.to_bits()) | u64::from(v.y.to_bits()) << 32, u64::from(v.z.to_bits())]
}

/// A position given back in two cells.
pub(super) fn from_cells(r: &[u64]) -> V3 {
    v3(f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32))
}

/// A float in a cell (its low 4 bytes).
fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

/// A whole number in a cell (its low 4 bytes).
fn i(n: i32) -> u64 {
    u64::from(n as u32)
}

fn b(on: bool) -> u64 {
    u64::from(on)
}

fn thing(r: [u64; 4]) -> Thing {
    [r[0], r[1]]
}

fn yes(r: [u64; 4]) -> bool {
    r[0] & 0xFF != 0
}

fn float(r: [u64; 4]) -> f32 {
    f32::from_bits(r[0] as u32)
}

fn int(r: [u64; 4]) -> i32 {
    r[0] as u32 as i32
}

/// `args` of a thing followed by more cells.
fn with(t: Thing, more: &[u64]) -> Vec<u64> {
    let mut v = vec![t[0], t[1]];
    v.extend_from_slice(more);
    v
}

fn me() -> Thing {
    thing(call(id::PLAYER_CHARACTER, &[]))
}

fn vehicle_of(me: Thing) -> Thing {
    thing(call(id::VEHICLE_IN_USE, &with(me, &[b(false)])))
}

/// What moves when the player moves: the vehicle when in one.
fn mover(me: Thing) -> Thing {
    let v = vehicle_of(me);
    if is(v) { v } else { me }
}

fn position(t: Thing) -> V3 {
    from_cells(&call(id::POSITION, &with(t, &[b(false)])))
}

fn put(t: Thing, at: V3) {
    let [p0, p1] = cells(at);
    call(id::SET_POSITION, &with(t, &[p0, p1, b(false), b(false), b(false), b(false), f(-1.0)]));
}

fn offset(t: Thing, by: V3) -> V3 {
    let [p0, p1] = cells(by);
    from_cells(&call(id::OFFSET_IN_WORLD, &with(t, &[p0, p1])))
}

fn set(id: u64, t: Thing, on: bool) {
    call(id, &with(t, &[b(on)]));
}

fn set_f(id: u64, t: Thing, x: f32) {
    call(id, &with(t, &[f(x)]));
}

/// A push up and along the way it faces.
fn launch(t: Thing, forward: f32, up: f32) {
    let d = from_cells(&call(id::FORWARD, &with(t, &[])));
    let [p0, p1] = cells(v3(d.x * forward, d.y * forward, up));
    call(id::SET_VELOCITY, &with(t, &[p0, p1]));
}

/// The ground's height under `at`, if its collision is in.
fn ground(at: V3) -> Option<f32> {
    let mut z = 0f32;
    let mut normal = [0f32; 4];
    let [p0, p1] = cells(v3(at.x, at.y, 1000.0));
    let found = yes(call(id::GROUND_HEIGHT, &[p0, p1, &mut z as *mut f32 as u64, normal.as_mut_ptr() as u64]));
    found.then_some(z)
}

fn repair(v: Thing) {
    call(id::REPAIR, &with(v, &[]));
    set_f(id::ENGINE_HEALTH, v, 1000.0);
    set_f(id::BODY_HEALTH, v, 1000.0);
    set_f(id::TANK_HEALTH, v, 1000.0);
    set_f(id::DIRT, v, 0.0);
}

/// joaat, the 32-bit name hash of the weather names (lower case).
pub(super) fn joaat(name: &str) -> u32 {
    let mut h: u32 = 0;
    for c in name.bytes() {
        h = h.wrapping_add(u32::from(c.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// A model's 64-bit key: the low 64 bits of MurmurHash3 x64-128 (seed 0) of its lower-case name (as MandyMenu
/// and Kerosene work it out; the title's own cheat models check it).
pub(super) fn model_key(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    let fmix = |mut k: u64| {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    };
    let data = name.to_ascii_lowercase().into_bytes();
    let (mut h1, mut h2) = (0u64, 0u64);
    let mut blocks = data.chunks_exact(16);
    for block in &mut blocks {
        let k1 = u64::from_le_bytes(block[..8].try_into().unwrap_or_default());
        let k2 = u64::from_le_bytes(block[8..].try_into().unwrap_or_default());
        h1 ^= k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1 = h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
        h2 ^= k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2 = h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let tail = blocks.remainder();
    let mut padded = [0u8; 16];
    padded[..tail.len()].copy_from_slice(tail);
    let k1 = u64::from_le_bytes(padded[..8].try_into().unwrap_or_default());
    let k2 = u64::from_le_bytes(padded[8..].try_into().unwrap_or_default());
    if tail.len() > 8 {
        h2 ^= k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    }
    if !tail.is_empty() {
        h1 ^= k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    }
    h1 ^= data.len() as u64;
    h2 ^= data.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

// ---------------------------------------------------------------------------------------------------------
// What the menu asks for, what the switches hold, and the choices.

/// One thing to do, once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Waypoint,
    NearestVehicle,
    ToOther,
    BringOther,
    /// Metres forward and up from where the player (or their vehicle) is.
    Step(i8, i8),
    /// OdysseyVI 1.1.3B53: the named place of that number in [`super::locations::PLACES`].
    GoPlace(u16),
    /// OdysseyVI 1.1.3B55: the newest waypoint another player shared.
    GoMarker,
    /// The saved spot of that number (from 0) in `saved-spots.txt`.
    GoSpot(u16),
    LaunchUp,
    Repair,
    Boost,
    Stop,
    Jump,
    FixTyres,
    Flip,
    /// OdysseyVI 1.1.3B67: the next livery on the vehicle the player is in, told to the room.
    LiveryNext,
    DoorsOpen,
    DoorsShut,
    Lock,
    Unlock,
    EngineOn,
    ClearArea,
    /// The clock to this hour, :00.
    ClockTo(u8),
    HourBack,
    /// A choice changed: applied once (weather, rain, wind, gravity).
    Apply(Choice),
    /// The vehicle just spawned, of this model: the player put in its driver's seat once it is there.
    GetIn(u64),
    /// OdysseyVI 1.1.3B46: next to the other player of this number (multiplayer).
    GoPlayer(u16),
}

/// The switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Held {
    PoliceIgnore,
    EveryoneIgnore,
    NoRagdoll,
    Invisible,
    Stamina,
    SuperJump,
    Freeze,
    EndlessClip,
    ExplosiveAim,
    OneShot,
    VehicleGod,
    VehicleRepair,
    StayOn,
    NoClip,
    NoPolice,
    NoTrains,
    NoBoats,
    EveryoneFlees,
    PcClock,
    KeepWeather,
    /// OdysseyVI 1.1.3B44: a free camera (Kerosene's no-clip one: you're hidden while it flies, and put back
    /// where you started when it's turned off).
    FreeCam,
    /// OdysseyVI 1.1.3B44: position and speed on screen while the menu is closed (the menu's own card).
    ShowHud,
    /// OdysseyVI 1.1.3B45: cars that turn up away from the player removed (ones nobody's mission needs).
    ClearFarCars,
    GetInSpawned,
}

const HELD: usize = 24;
static HOLDS: [AtomicBool; HELD] = [const { AtomicBool::new(false) }; HELD];
/// "Get in after spawning" is on to start with (Kerosene's default), so it has its own.
static GET_IN: AtomicBool = AtomicBool::new(true);

fn switch(h: Held) -> &'static AtomicBool {
    if h == Held::GetInSpawned { &GET_IN } else { &HOLDS[h as usize] }
}

pub(super) fn held(h: Held) -> bool {
    switch(h).load(Ordering::Relaxed)
}

/// Turns a switch over; its new state.
pub(super) fn flip(h: Held) -> bool {
    let on = !switch(h).fetch_xor(true, Ordering::Relaxed);
    log(&format!("script: {h:?} {}", if on { "on" } else { "off" }));
    on
}

/// The choices, each a list of options (the first: the game's own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Run,
    Power,
    Traffic,
    People,
    Gravity,
    Speed,
    Weather,
    Rain,
    Wind,
}

const CHOICES: usize = 9;
static CHOSEN: [AtomicU8; CHOICES] = [const { AtomicU8::new(0) }; CHOICES];

/// OdysseyVI 1.1.3B44: up to x1.5 (Kerosene found the game drops a move rate above 1.15, which B43's x1.25
/// to x3 asked for; the rest is a small push, [`spawn::run_boost`]).
const RUN: [(&str, f32); 6] = [("Normal", 1.0), ("x1.1", 1.1), ("x1.2", 1.2), ("x1.3", 1.3), ("x1.4", 1.4), ("x1.5", 1.5)];
const POWER: [(&str, f32); 6] = [("Normal", 1.0), ("x2", 2.0), ("x5", 5.0), ("x10", 10.0), ("x25", 25.0), ("x50", 50.0)];
const AMOUNT: [(&str, f32); 7] =
    [("Normal", 1.0), ("None", 0.0), ("x0.25", 0.25), ("x0.5", 0.5), ("x0.75", 0.75), ("x1.5", 1.5), ("x2", 2.0)];
const GRAVITY: [(&str, f32); 4] = [("Normal", 0.0), ("Low", 1.0), ("Very low", 2.0), ("None", 3.0)];
const SPEED: [(&str, f32); 4] = [("Normal", 1.0), ("x0.75", 0.75), ("x0.5", 0.5), ("x0.25", 0.25)];
/// The weathers ViceMenu offers: shown name, the game's name.
const WEATHERS: [(&str, &str); 12] = [
    ("The game's", ""),
    ("Sunny", "sunny"),
    ("Clear", "am_clear"),
    ("High pressure", "highpressure"),
    ("Mixed", "am_mixed"),
    ("Fog", "fog"),
    ("Heavy fog", "am_fog"),
    ("Heavy rain", "am_heavyrain"),
    ("Thunderstorm", "am_thunder_storm"),
    ("Lightning", "am_thunder_lightning_au"),
    ("Tropical storm", "am_tropical_storm"),
    ("Hurricane", "hurricane"),
];
/// Rain and wind: the first option leaves the game's own as it is (nothing is set).
const RAIN: [(&str, f32); 5] = [("Not set", 0.0), ("None", 0.0), ("Light", 0.25), ("Medium", 0.5), ("Heavy", 1.0)];
const WIND: [(&str, f32); 5] = [("Not set", 0.0), ("Still", 0.0), ("Breeze", 3.0), ("Windy", 8.0), ("Gale", 12.0)];

fn options(c: Choice) -> usize {
    match c {
        Choice::Run => RUN.len(),
        Choice::Power => POWER.len(),
        Choice::Traffic | Choice::People => AMOUNT.len(),
        Choice::Gravity => GRAVITY.len(),
        Choice::Speed => SPEED.len(),
        Choice::Weather => WEATHERS.len(),
        Choice::Rain => RAIN.len(),
        Choice::Wind => WIND.len(),
    }
}

fn chosen(c: Choice) -> usize {
    usize::from(CHOSEN[c as usize].load(Ordering::Relaxed)) % options(c)
}

/// A choice's option now, as the menu shows it.
pub(super) fn choice_text(c: Choice) -> String {
    let n = chosen(c);
    match c {
        Choice::Run => RUN[n].0,
        Choice::Power => POWER[n].0,
        Choice::Traffic | Choice::People => AMOUNT[n].0,
        Choice::Gravity => GRAVITY[n].0,
        Choice::Speed => SPEED[n].0,
        Choice::Weather => WEATHERS[n].0,
        Choice::Rain => RAIN[n].0,
        Choice::Wind => WIND[n].0,
    }
    .to_string()
}

/// The next option of a choice (and, for the ones applied once, asks for it); what it is now.
pub(super) fn next(c: Choice) -> String {
    let n = (chosen(c) + 1) % options(c);
    CHOSEN[c as usize].store(n as u8, Ordering::Relaxed);
    if matches!(c, Choice::Weather | Choice::Rain | Choice::Wind | Choice::Gravity) {
        ask(Act::Apply(c));
    }
    log(&format!("script: {c:?} -> {}", choice_text(c)));
    choice_text(c)
}

// ---------------------------------------------------------------------------------------------------------
// The state the menu shows, and the queue.

const OFF: u8 = 0;
const WAITING: u8 = 1;
const RUNNING: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(OFF);
static QUEUE: Mutex<Vec<Act>> = Mutex::new(Vec::new());

/// How the features stand, for the menu.
pub(super) fn state_text() -> &'static str {
    match STATE.load(Ordering::Relaxed) {
        RUNNING => "Running",
        WAITING => "Waiting for the game",
        _ => "Off",
    }
}

/// Asks for `act` on the next script frame; what to tell the user.
pub(super) fn ask(act: Act) -> String {
    if STATE.load(Ordering::Relaxed) == OFF {
        return "Off: turned off in the launcher, or not found in this game".into();
    }
    let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() >= 16 {
        return "Busy: wait a moment".into();
    }
    q.push(act);
    if STATE.load(Ordering::Relaxed) == RUNNING { "On its way…".into() } else { "Asked: done once you're in the game".into() }
}

/// The spawner made a vehicle of `model`: the player gets in, when that's on.
pub(super) fn spawned(model: u64) {
    // OdysseyVI 1.1.3B51: the multiplayer room makes one there too.
    spawn::net::vehicle_spawned(model);
    if held(Held::GetInSpawned) && STATE.load(Ordering::Relaxed) == RUNNING {
        QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(Act::GetIn(model));
    }
}

/// A saved spot of `saved-spots.txt`: its name and where. Lines as "Save this spot" writes them
/// (`Spot 3  X 1.0  Y 2.0  Z 3.0`); the text before " X " is the name, so a line can be renamed.
pub(super) fn parse_spot(line: &str) -> Option<(String, V3)> {
    let at = line.find(" X ")?;
    let name = line[..at].trim().to_string();
    let words: Vec<&str> = line[at..].split_whitespace().collect();
    let take = |key: &str| -> Option<f32> {
        let k = words.iter().position(|w| *w == key)?;
        words.get(k + 1)?.parse::<f32>().ok().filter(|v| v.is_finite())
    };
    Some((if name.is_empty() { "Spot".into() } else { name }, v3(take("X")?, take("Y")?, take("Z")?)))
}

/// The saved spots.
pub(super) fn spots() -> Vec<(String, V3)> {
    std::fs::read_to_string(out_dir().join("saved-spots.txt"))
        .map(|t| t.lines().filter_map(parse_spot).collect())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------------------
// The hook in "the player's character".

/// Routes "the player's character" (its first check: `cmp dword [rcx+0x10], 0 ; mov r64, rcx`, or the
/// short `js` form) through a stub calling [`script_call`].
///
/// # Safety
/// At install: the image mapped at `base`, nothing of the game running yet.
pub(super) unsafe fn hook(base: usize, checks: &HashMap<u64, usize>) -> Result<(), String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    for &needed in id::ALL.iter().chain(spawn::all_ids().iter()) {
        if entry(needed).is_none() {
            log(&format!("script: command {needed:#018x} not found (what uses it does nothing)"));
        }
    }
    for needed in [id::PLAYER_CHARACTER, id::FRAME_COUNT, id::THIS_THREAD] {
        entry(needed).ok_or_else(|| format!("the command {needed:#018x} wasn't found"))?;
    }
    let at = base + checks.get(&id::PLAYER_CHARACTER).ok_or("the player's character command has no check")?;
    let mut bytes = [0u8; 7];
    if !read_bytes(at, &mut bytes) || bytes[..4] != [0x83, 0x79, 0x10, 0x00] {
        return Err("the player's character command isn't what was expected".into());
    }
    let orig: &[u8] = if (bytes[4] == 0x48 || bytes[4] == 0x49) && bytes[5] == 0x89 && bytes[6] & 0xF8 == 0xC8 {
        &bytes
    } else if bytes[4] == 0x78 {
        &bytes[..6]
    } else {
        return Err("the player's character command isn't what was expected".into());
    };
    let stub = crate::code_stubs::near_sized(at, 256).ok_or("no memory near the game's code")?;
    let code = super::stub_code(stub, script_call as extern "win64" fn(u32, usize) as usize, 0, at, orig)
        .ok_or("the stub couldn't be made")?;
    let jump = crate::code_stubs::jump(at, stub).ok_or("the stub is out of reach")?;
    let mut patch = vec![0x90u8; orig.len()];
    patch[..5].copy_from_slice(&jump);
    // SAFETY: our fresh memory; then the command's whole first instructions (its check and the next),
    // made writable for the write, before any of the game runs.
    unsafe {
        std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len());
        FlushInstructionCache(GetCurrentProcess(), stub as *const _, code.len());
        let mut old = 0;
        if VirtualProtect(at as *const _, patch.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("Windows wouldn't make the game's code writable".into());
        }
        std::ptr::copy_nonoverlapping(patch.as_ptr(), at as *mut u8, patch.len());
        VirtualProtect(at as *const _, patch.len(), old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, patch.len());
    }
    STATE.store(WAITING, Ordering::Relaxed);
    Ok(())
}

/// One script frame at a time, never two at once.
static TICKING: AtomicBool = AtomicBool::new(false);

/// Called by the stub each time a script asks for the player's character, with the call's context.
extern "win64" fn script_call(_what: u32, ctx: usize) {
    // SAFETY: the game's call context of this command, as its own code reads it next.
    let count = unsafe { ((ctx + 0x10) as *const i32).read_volatile() };
    if count < 0 || TICKING.swap(true, Ordering::Acquire) {
        return;
    }
    if catch_unwind(AssertUnwindSafe(tick)).is_err() {
        log("script: a frame's work failed; the features stop");
        STATE.store(OFF, Ordering::Relaxed);
        TICKING.store(true, Ordering::Release);
        return;
    }
    TICKING.store(false, Ordering::Release);
}

/// Which script thread runs the features: the one that asked most over [`ELECT_FRAMES`] frames, until it
/// stops asking for [`LOST_FRAMES`] (its script ended).
struct Election {
    last_frame: i32,
    start: Option<i32>,
    chosen: Option<(i32, i32)>,
    seen: Vec<(i32, i32, i32)>,
}

const ELECT_FRAMES: i32 = 60;
const LOST_FRAMES: i32 = 90;

static ELECTION: Mutex<Election> = Mutex::new(Election { last_frame: i32::MIN, start: None, chosen: None, seen: Vec::new() });

/// Whether `thread`'s call in `frame` should run the features.
fn elected(e: &mut Election, frame: i32, thread: i32) -> bool {
    if let Some((chosen, seen_at)) = e.chosen {
        if chosen == thread {
            e.chosen = Some((chosen, frame));
            return true;
        }
        if frame.wrapping_sub(seen_at) < LOST_FRAMES {
            return false;
        }
        log(&format!("script: thread {chosen} stopped; choosing another"));
        e.chosen = None;
        e.start = None;
    }
    if e.start.is_none() {
        e.start = Some(frame);
        e.seen.clear();
    }
    let start = e.start.unwrap_or(frame);
    match e.seen.iter_mut().find(|s| s.0 == thread) {
        Some(s) if s.2 != frame => {
            s.1 += 1;
            s.2 = frame;
        }
        Some(_) => {}
        None => e.seen.push((thread, 1, frame)),
    }
    if frame.wrapping_sub(start) < ELECT_FRAMES {
        return false;
    }
    let Some(&(best, frames, _)) = e.seen.iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))) else { return false };
    log(&format!("script: features run in script thread {best} (it asked on {frames} of {} frames)", frame.wrapping_sub(start)));
    e.chosen = Some((best, frame));
    best == thread
}

fn tick() {
    let frame = int(call(id::FRAME_COUNT, &[]));
    let Ok(mut e) = ELECTION.try_lock() else { return };
    if frame == e.last_frame {
        return;
    }
    let thread = int(call(id::THIS_THREAD, &[]));
    if thread <= 0 || !elected(&mut e, frame, thread) {
        return;
    }
    e.last_frame = frame;
    drop(e);
    frame_work();
}

// ---------------------------------------------------------------------------------------------------------
// A script frame's work.

struct Work {
    /// The switches as they were last frame (to undo one turned off).
    was: [bool; HELD],
    /// The choices as they were last frame.
    was_chosen: [usize; CHOICES],
    god_was: bool,
    last_slow: Option<Instant>,
    /// A waypoint being gone to: where, and until when the ground is waited for.
    /// Where to land once the ground is in, until when, and its name (1.1.3B53: named places too).
    waypoint: Option<(V3, Instant, String)>,
    /// A spawned vehicle to get into: its model and the frames left to find it.
    get_in: Option<(u64, u32)>,
    jumping: bool,
    /// Where the free camera started (1.1.3B44).
    cam_start: Option<V3>,
}

static WORK: Mutex<Work> = Mutex::new(Work {
    was: [false; HELD],
    was_chosen: [0; CHOICES],
    god_was: false,
    last_slow: None,
    waypoint: None,
    get_in: None,
    jumping: false,
    cam_start: None,
});

fn frame_work() {
    let me = me();
    if !is(me) {
        return;
    }
    if STATE.swap(RUNNING, Ordering::Relaxed) != RUNNING {
        log("script: running in the game");
    }
    let Ok(mut w) = WORK.try_lock() else { return };
    let asked: Vec<Act> = std::mem::take(&mut *QUEUE.lock().unwrap_or_else(|e| e.into_inner()));
    for act in asked {
        let line = run(act, me, &mut w);
        if !line.is_empty() {
            log(&format!("script: {act:?}: {line}"));
            set_status(&line);
        }
    }
    every_frame(me, &mut w);
    let slow = w.last_slow.is_none_or(|t| t.elapsed() >= Duration::from_millis(500));
    if slow {
        w.last_slow = Some(Instant::now());
        every_half_second(me);
    }
    let now: [bool; HELD] = std::array::from_fn(|i| HOLDS[i].load(Ordering::Relaxed));
    for (n, (&was, &is_now)) in w.was.iter().zip(now.iter()).enumerate() {
        if was && !is_now {
            turned_off(n, me);
        }
    }
    // OdysseyVI 1.1.3B44: the free camera off: back where it started.
    if !now[Held::FreeCam as usize]
        && let Some(start) = w.cam_start.take()
    {
        put(mover(me), start);
    }
    w.was = now;
    let god = super::GOD.load(Ordering::Relaxed);
    if w.god_was && !god {
        set(id::INVINCIBLE, me, false);
        set(id::CAN_BE_HURT, me, true);
    }
    w.god_was = god;
    let chosen_now: [usize; CHOICES] = std::array::from_fn(|i| usize::from(CHOSEN[i].load(Ordering::Relaxed)));
    let back_to_normal = |c: Choice| w.was_chosen[c as usize] != 0 && chosen_now[c as usize] == 0;
    if back_to_normal(Choice::Run) {
        set_f(id::MOVE_RATE, me, 1.0);
    }
    if back_to_normal(Choice::Power) {
        let v = vehicle_of(me);
        if is(v) {
            set_f(id::POWER, v, 1.0);
        }
    }
    if back_to_normal(Choice::Speed) {
        call(id::GAME_SPEED, &[f(1.0)]);
    }
    w.was_chosen = chosen_now;
    drop(w);
    // OdysseyVI 1.1.3B44: the weapons read once, the borrowed person kept up with, and the jobs.
    spawn::validate_weapons();
    spawn::transform_frame(me);
    spawn::far_cars_frame(me);
    spawn::net::frame(me);
    // OdysseyVI 1.1.3B53: pinned statuses, freeze everyone, riot.
    spawn::story::frame(me);
    spawn::run_jobs();
}

/// 1.1.3B67: the livery the player has picked (0 to 15, round again), since the game has no reading of one.
static LIVERY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

fn next_livery() -> i32 {
    use std::sync::atomic::Ordering;
    let n = (LIVERY.load(Ordering::Relaxed) + 1).rem_euclid(16);
    LIVERY.store(n, Ordering::Relaxed);
    n
}

fn run(act: Act, me: Thing, w: &mut Work) -> String {
    let in_vehicle = || {
        let v = vehicle_of(me);
        is(v).then_some(v)
    };
    const NO_VEHICLE: &str = "Get in a vehicle first";
    match act {
        Act::Waypoint => {
            if !yes(call(id::WAYPOINT_SET, &[])) {
                return "No waypoint set on the map".into();
            }
            let to = from_cells(&call(id::WAYPOINT, &[]));
            // High up first, then onto the ground once its collision is in (a few frames to seconds).
            w.waypoint = Some((to, Instant::now() + Duration::from_secs(4), "the waypoint".into()));
            put(mover(me), v3(to.x, to.y, 800.0));
            format!("Going to the waypoint ({:.0}, {:.0})…", to.x, to.y)
        }
        // OdysseyVI 1.1.3B53: a named place: as the waypoint, onto the ground once it's in (its height
        // when known and the ground doesn't load).
        // OdysseyVI 1.1.3B55: the newest waypoint another player shared.
        Act::GoMarker => match spawn::net::sync::last_waypoint() {
            Some(m) => {
                w.waypoint = Some((m.at, Instant::now() + Duration::from_secs(5), format!("{}'s waypoint", m.name)));
                put(mover(me), v3(m.at.x, m.at.y, 800.0));
                format!("Going to {}'s waypoint…", m.name)
            }
            None => "No one has shared a waypoint".into(),
        },
        Act::GoPlace(n) => match super::locations::PLACES.get(usize::from(n)) {
            Some(&(name, _, _, _, x, y, z, _)) => {
                let to = v3(x, y, z);
                w.waypoint = Some((to, Instant::now() + Duration::from_secs(5), name.to_string()));
                put(mover(me), v3(x, y, 800.0));
                log(&format!("script: going to {name} ({x:.0}, {y:.0})"));
                format!("Going to {name}…")
            }
            None => "Not a place".into(),
        },
        Act::NearestVehicle => {
            let [p0, p1] = cells(position(me));
            let v = thing(call(id::CLOSEST_VEHICLE, &[p0, p1, f(50.0), 0, i(70)]));
            if !is(v) {
                return "No vehicle within 50 m".into();
            }
            call(id::INTO_VEHICLE, &[me[0], me[1], v[0], v[1], i(-1)]);
            "Into the nearest vehicle".into()
        }
        Act::ToOther | Act::BringOther => {
            let other = thing(call(id::OTHER_CHARACTER, &[]));
            if !is(other) {
                return "The other character isn't around".into();
            }
            if act == Act::BringOther {
                put(other, offset(me, v3(0.0, 2.5, 0.0)));
                return "Brought the other character".into();
            }
            let at = position(other);
            if !(-100.0..3000.0).contains(&at.z) {
                return "The other character is off the map just now".into();
            }
            put(mover(me), offset(other, v3(0.0, -2.5, 0.0)));
            "Went to the other character".into()
        }
        Act::Step(forward, up) => {
            let m = mover(me);
            put(m, offset(m, v3(0.0, f32::from(forward), f32::from(up))));
            String::new()
        }
        Act::GoSpot(n) => match spots().into_iter().nth(usize::from(n)) {
            Some((name, at)) => {
                put(mover(me), at);
                format!("Went to {name} ({:.1}, {:.1}, {:.1})", at.x, at.y, at.z)
            }
            None => "That spot isn't in saved-spots.txt any more".into(),
        },
        Act::LaunchUp => {
            launch(me, 0.0, 25.0);
            String::new()
        }
        Act::Repair | Act::Boost | Act::Stop | Act::Jump | Act::FixTyres | Act::Flip | Act::LiveryNext => {
            let Some(v) = in_vehicle() else { return NO_VEHICLE.into() };
            match act {
                Act::Repair => {
                    repair(v);
                    "Vehicle repaired and cleaned".into()
                }
                Act::LiveryNext => {
                    // 1.1.3B67: the livery picked here, put on the car and told to the room. There's no
                    // reading of a vehicle's own livery, so this is the player's choice, not a mirror of one.
                    let n = next_livery();
                    if !yes(call(spawn::net::appearance::id::SET_VEHICLE_LIVERY, &with(v, &[i(n)]))) {
                        return "The game didn't take a livery".into();
                    }
                    spawn::net::send_bag(spawn::net::appearance::LOOK_KEY, &spawn::net::appearance::encode_look(Some(n), None));
                    format!("Livery {n}")
                }
                Act::Boost => {
                    let speed = float(call(id::SPEED, &with(v, &[]))) + 15.0;
                    call(id::FORWARD_SPEED, &with(v, &[f(speed), b(false)]));
                    String::new()
                }
                Act::Stop => {
                    call(id::FORWARD_SPEED, &with(v, &[f(0.0), b(false)]));
                    String::new()
                }
                Act::Jump => {
                    let speed = float(call(id::SPEED, &with(v, &[])));
                    launch(v, speed, 9.0);
                    String::new()
                }
                Act::FixTyres => {
                    for t in 0..8 {
                        call(id::TYRE_FIXED, &with(v, &[i(t)]));
                    }
                    "Tyres fixed".into()
                }
                _ => {
                    let r = from_cells(&call(id::ROTATION, &with(v, &[i(2)])));
                    let [p0, p1] = cells(v3(0.0, 0.0, r.z));
                    call(id::SET_ROTATION, &with(v, &[p0, p1, i(2), b(true)]));
                    "Flipped upright".into()
                }
            }
        }
        Act::DoorsOpen | Act::DoorsShut | Act::Lock | Act::Unlock | Act::EngineOn => {
            let Some(v) = in_vehicle() else { return NO_VEHICLE.into() };
            match act {
                Act::DoorsOpen => {
                    for d in 0..6 {
                        call(id::DOOR_OPEN, &with(v, &[i(d), b(false), b(false)]));
                    }
                    "Doors open".into()
                }
                Act::DoorsShut => {
                    set(id::DOORS_SHUT, v, false);
                    "Doors shut".into()
                }
                Act::Lock => {
                    call(id::DOORS_LOCKED, &with(v, &[i(2)]));
                    "Doors locked".into()
                }
                Act::Unlock => {
                    call(id::DOORS_LOCKED, &with(v, &[i(1)]));
                    "Doors unlocked".into()
                }
                _ => {
                    call(id::ENGINE_ON, &with(v, &[b(true), b(true), b(false)]));
                    "Engine on".into()
                }
            }
        }
        Act::ClearArea => {
            let [p0, p1] = cells(position(me));
            call(id::CLEAR_AREA, &[p0, p1, f(50.0), 0]);
            "Cleared everything within 50 m".into()
        }
        Act::ClockTo(hour) => {
            call(id::CLOCK_TIME, &[i(i32::from(hour)), 0, 0, b(false)]);
            format!("Time {hour:02}:00")
        }
        Act::HourBack => {
            let hour = (int(call(id::CLOCK_HOURS, &[])) + 23).rem_euclid(24);
            let minute = int(call(id::CLOCK_MINUTES, &[])).clamp(0, 59);
            call(id::CLOCK_TIME, &[i(hour), i(minute), 0, b(false)]);
            format!("Time {hour:02}:{minute:02}")
        }
        Act::Apply(c) => {
            apply(c);
            format!("{c:?}: {}", choice_text(c))
        }
        Act::GetIn(model) => {
            w.get_in = Some((model, 90));
            String::new()
        }
        Act::GoPlayer(n) => match spawn::net::where_is(n) {
            Some(at) => {
                put(mover(me), v3(at.x + 1.5, at.y, at.z));
                "Went to them".into()
            }
            None => "Where they are isn't known yet".into(),
        },
    }
}

/// A choice applied once.
fn apply(c: Choice) {
    let n = chosen(c);
    match c {
        Choice::Weather if n > 0 => {
            call(id::WEATHER, &[u64::from(joaat(WEATHERS[n].1)), b(true), b(false), b(true), f(0.0), b(false), b(false)]);
        }
        Choice::Rain if n > 0 => {
            call(id::RAIN, &[f(RAIN[n].1)]);
        }
        Choice::Wind if n > 0 => {
            call(id::WIND, &[f(WIND[n].1)]);
        }
        Choice::Gravity => {
            call(id::GRAVITY, &[i(GRAVITY[n].1 as i32)]);
        }
        _ => {}
    }
}

fn every_frame(me: Thing, w: &mut Work) {
    let run = chosen(Choice::Run);
    if run > 0 {
        spawn::run_boost(me, RUN[run].1);
    }
    if held(Held::NoClip) || held(Held::FreeCam) {
        no_clip(me);
    }
    // OdysseyVI 1.1.3B44: the free camera: hidden while it flies; where it started kept.
    if held(Held::FreeCam) {
        if w.cam_start.is_none() {
            w.cam_start = Some(position(mover(me)));
        }
        set(id::VISIBLE, me, false);
    }
    // Traffic and people: the choice, or none at all with the launcher's No traffic / No pedestrians.
    let off = super::POP_OFF.load(Ordering::Relaxed);
    let traffic = if off & super::POP_TRAFFIC != 0 { Some(0.0) } else { (chosen(Choice::Traffic) > 0).then_some(AMOUNT[chosen(Choice::Traffic)].1) };
    if let Some(x) = traffic {
        for amount in [id::TRAFFIC_AMOUNT, id::RANDOM_TRAFFIC_AMOUNT, id::PARKED_AMOUNT] {
            call(amount, &[f(x)]);
        }
    }
    let people = if off & super::POP_PEOPLE != 0 { Some(0.0) } else { (chosen(Choice::People) > 0).then_some(AMOUNT[chosen(Choice::People)].1) };
    if let Some(x) = people {
        for amount in [id::PEOPLE_AMOUNT, id::SCENARIO_PEOPLE_AMOUNT] {
            call(amount, &[f(x)]);
        }
    }
    let speed = chosen(Choice::Speed);
    if speed > 0 {
        call(id::GAME_SPEED, &[f(SPEED[speed].1)]);
    }
    if held(Held::EveryoneFlees) {
        call(id::EVERYONE_FLEES, &with(me, &[]));
    }
    if held(Held::SuperJump) {
        let jumping = yes(call(id::IS_JUMPING, &with(me, &[])));
        if jumping && !w.jumping {
            launch(me, 8.0, 16.0);
        }
        w.jumping = jumping;
    }
    if (held(Held::ExplosiveAim) || held(Held::OneShot)) && yes(call(id::IS_SHOOTING, &with(me, &[]))) {
        let player = int(call(id::PLAYER_NUMBER, &[]));
        let mut target: Thing = [0, 0];
        if yes(call(id::AIMED_AT, &[i(player), target.as_mut_ptr() as u64])) && is(target) {
            if held(Held::OneShot) && yes(call(id::IS_A_CHARACTER, &with(target, &[]))) {
                call(id::SET_HEALTH, &with(target, &[i(0), me[0], me[1], b(false), b(false)]));
            }
            if held(Held::ExplosiveAim) {
                let [p0, p1] = cells(position(target));
                call(id::EXPLOSION, &[p0, p1, i(2), f(1.0), b(true), b(false), f(0.5)]);
            }
        }
    }
    let power = chosen(Choice::Power);
    if power > 0 {
        let v = vehicle_of(me);
        if is(v) {
            set_f(id::POWER, v, POWER[power].1);
        }
    }
    if let Some((to, until, name)) = w.waypoint.clone() {
        let m = mover(me);
        let [p0, p1] = cells(v3(to.x, to.y, 800.0));
        call(id::LOAD_GROUND_AT, &[p0, p1]);
        if let Some(z) = ground(to) {
            put(m, v3(to.x, to.y, z + 1.0));
            w.waypoint = None;
            set_status(&format!("Teleported to {name}"));
            log(&format!("script: teleported to {name}"));
        } else if Instant::now() > until {
            if to.z > 1.0 {
                put(m, v3(to.x, to.y, to.z + 1.0));
            }
            w.waypoint = None;
            set_status(&format!("The ground didn't load in time: placed at {name}'s height"));
        } else {
            put(m, v3(to.x, to.y, 800.0));
        }
    }
    if let Some((model, left)) = w.get_in {
        let [p0, p1] = cells(position(me));
        let v = thing(call(id::CLOSEST_VEHICLE, &[p0, p1, f(20.0), 0, i(70)]));
        if is(v) && call(id::MODEL, &with(v, &[]))[0] == model {
            call(id::INTO_VEHICLE, &[me[0], me[1], v[0], v[1], i(-1)]);
            w.get_in = None;
            log("script: got into the spawned vehicle");
        } else if left <= 1 {
            w.get_in = None;
            log("script: the spawned vehicle wasn't found nearby to get into");
        } else {
            w.get_in = Some((model, left - 1));
        }
    }
}

fn every_half_second(me: Thing) {
    if super::GOD.load(Ordering::Relaxed) {
        set(id::INVINCIBLE, me, true);
        set(id::CAN_BE_HURT, me, false);
    }
    if held(Held::PoliceIgnore) {
        set(id::POLICE_IGNORE, me, true);
    }
    if held(Held::EveryoneIgnore) {
        set(id::EVERYONE_IGNORE, me, true);
    }
    if held(Held::NoRagdoll) {
        set(id::CAN_RAGDOLL, me, false);
    }
    if held(Held::Invisible) {
        set(id::VISIBLE, me, false);
    }
    if held(Held::Stamina) {
        set_f(id::RESTORE_STAMINA, me, 100.0);
    }
    if held(Held::Freeze) {
        set(id::FREEZE, me, true);
    }
    if held(Held::EndlessClip) {
        set(id::ENDLESS_CLIP, me, true);
    }
    if held(Held::StayOn) {
        call(id::STAYS_ON, &with(me, &[i(1)]));
    }
    let v = vehicle_of(me);
    if is(v) {
        if held(Held::VehicleGod) {
            set(id::INVINCIBLE, v, true);
            set(id::SHOWS_DAMAGE, v, false);
            set(id::TYRES_BURST, v, false);
        }
        if held(Held::VehicleRepair) {
            repair(v);
        }
    }
    if held(Held::PcClock) {
        let (h, m, s) = local_time();
        call(id::CLOCK_TIME, &[i(h), i(m), i(s), b(false)]);
    }
    if held(Held::KeepWeather) {
        apply(Choice::Weather);
    }
    if held(Held::NoPolice) {
        call(id::RANDOM_POLICE, &[b(false)]);
    }
    if held(Held::NoTrains) {
        call(id::RANDOM_TRAINS, &[b(false)]);
    }
    if held(Held::NoBoats) {
        call(id::RANDOM_BOATS, &[b(false)]);
    }
}

/// A switch turned off: what it held is let go.
/// Whether the launcher's No traffic is on (OdysseyVI 1.1.3B45).
fn pop_off_traffic() -> bool {
    super::POP_OFF.load(Ordering::Relaxed) & super::POP_TRAFFIC != 0
}

fn turned_off(n: usize, me: Thing) {
    let is_it = |h: Held| h as usize == n;
    if is_it(Held::PoliceIgnore) {
        set(id::POLICE_IGNORE, me, false);
    } else if is_it(Held::EveryoneIgnore) {
        set(id::EVERYONE_IGNORE, me, false);
    } else if is_it(Held::NoRagdoll) {
        set(id::CAN_RAGDOLL, me, true);
    } else if is_it(Held::Invisible) {
        set(id::VISIBLE, me, true);
    } else if is_it(Held::Freeze) {
        set(id::FREEZE, me, false);
    } else if is_it(Held::EndlessClip) {
        set(id::ENDLESS_CLIP, me, false);
    } else if is_it(Held::StayOn) {
        call(id::STAYS_ON, &with(me, &[i(0)]));
    } else if is_it(Held::VehicleGod) {
        let v = vehicle_of(me);
        if is(v) {
            set(id::INVINCIBLE, v, false);
            set(id::SHOWS_DAMAGE, v, true);
            set(id::TYRES_BURST, v, true);
        }
    } else if is_it(Held::NoClip) || is_it(Held::FreeCam) {
        let m = mover(me);
        set(id::FREEZE, m, false);
        call(id::COLLISION, &with(m, &[b(true), b(true), b(false)]));
        if is_it(Held::FreeCam) {
            set(id::VISIBLE, me, true);
        }
    } else if is_it(Held::NoPolice) {
        call(id::RANDOM_POLICE, &[b(true)]);
    } else if is_it(Held::NoTrains) {
        call(id::RANDOM_TRAINS, &[b(true)]);
    } else if is_it(Held::NoBoats) {
        call(id::RANDOM_BOATS, &[b(true)]);
    }
}

/// Flying through anything: W/S along the camera's view, Space/Ctrl up and down, Shift faster.
fn no_clip(me: Thing) {
    let m = mover(me);
    set(id::FREEZE, m, true);
    call(id::COLLISION, &with(m, &[b(false), b(false), b(false)]));
    if !super::foreground_is_ours() {
        return;
    }
    let p = position(m);
    let c = from_cells(&call(id::CAMERA_POSITION, &[]));
    let (dx, dy, dz) = (p.x - c.x, p.y - c.y, p.z - c.z);
    let len = (dx * dx + dy * dy + dz * dz).sqrt();
    if len < 0.01 {
        return;
    }
    let key = |k: u16| if super::down(k) { 1.0 } else { 0.0 };
    let along = key(0x57) - key(0x53); // W, S
    let up = key(0x20) - key(0x11); // Space, Ctrl
    if along == 0.0 && up == 0.0 {
        return;
    }
    let step = float(call(id::FRAME_TIME, &[]));
    if !step.is_finite() || step <= 0.0 {
        return;
    }
    let speed = (if super::down(0x10) { 60.0 } else { 15.0 }) * step.min(0.1);
    let to = v3(p.x + dx / len * along * speed, p.y + dy / len * along * speed, p.z + dz / len * along * speed + up * speed);
    put(m, to);
}

fn local_time() -> (i32, i32, i32) {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: a plain query into our own struct.
    let t = unsafe {
        let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    (i32::from(t.wHour), i32::from(t.wMinute), i32::from(t.wSecond))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_is_found_from_its_first_check() {
        let functions = [(0x1000, 0x1080), (0x2000, 0x2100), (0x3000, 0x3200)];
        let checks: HashMap<u64, usize> = [(1, 0x1007), (2, 0x2000), (3, 0x3060), (4, 0x4000), (5, 0x0800)].into_iter().collect();
        let found = entries_of(&functions, &checks);
        assert_eq!(found.get(&1), Some(&0x1000));
        assert_eq!(found.get(&2), Some(&0x2000));
        // Too far into its function, or in none.
        assert_eq!(found.get(&3), None);
        assert_eq!(found.get(&4), None);
        assert_eq!(found.get(&5), None);
    }

    #[test]
    fn positions_go_in_two_cells_and_back() {
        let p = v3(-29.25, 1234.5, 3.5);
        let c = cells(p);
        assert_eq!(c[0] as u32, (-29.25f32).to_bits());
        assert_eq!((c[0] >> 32) as u32, 1234.5f32.to_bits());
        assert_eq!(c[1], u64::from(3.5f32.to_bits()));
        assert_eq!(from_cells(&c), p);
        // Whole numbers take the low 4 bytes only, as the game's scripts pass them.
        assert_eq!(i(-1), 0xFFFF_FFFF);
    }

    #[test]
    fn weather_names_hash_as_the_game_does() {
        // joaat's well-known values.
        assert_eq!(joaat(""), 0);
        assert_eq!(joaat("a"), 0xCA2E_9442);
        assert_eq!(joaat("SUNNY"), joaat("sunny"));
    }

    #[test]
    fn saved_spots_are_read_with_their_names() {
        assert_eq!(parse_spot("Spot 3  X -29.3  Y 1200.5  Z 4.0"), Some(("Spot 3".into(), v3(-29.3, 1200.5, 4.0))));
        assert_eq!(parse_spot("Army base toilet X 1 Y 2 Z 3"), Some(("Army base toilet".into(), v3(1.0, 2.0, 3.0))));
        assert_eq!(parse_spot("no position here"), None);
        assert_eq!(parse_spot("Spot X 1 Y two Z 3"), None);
    }

    #[test]
    fn choices_cycle_round() {
        let before = chosen(Choice::Speed);
        for _ in 0..options(Choice::Speed) {
            next(Choice::Speed);
        }
        assert_eq!(chosen(Choice::Speed), before);
        assert!(!choice_text(Choice::Weather).is_empty());
    }

    #[test]
    fn the_thread_asking_most_is_chosen() {
        let mut e = Election { last_frame: i32::MIN, start: None, chosen: None, seen: Vec::new() };
        let mut won = false;
        for frame in 0..=ELECT_FRAMES {
            won |= elected(&mut e, frame, 7);
            if frame % 2 == 0 {
                won |= elected(&mut e, frame, 9);
            }
        }
        assert_eq!(e.chosen.map(|c| c.0), Some(7));
        assert!(elected(&mut e, ELECT_FRAMES + 1, 7));
        assert!(!elected(&mut e, ELECT_FRAMES + 1, 9));
        let _ = won;
    }

    #[test]
    fn every_switch_has_its_place() {
        assert_eq!(Held::GetInSpawned as usize, HELD - 1);
        assert_eq!(Choice::Wind as usize, CHOICES - 1);
        assert!(held(Held::GetInSpawned));
    }
}
