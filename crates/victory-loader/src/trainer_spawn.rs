//! OdysseyVI 1.1.3B44: making people, becoming them, weapons, bodyguards and animations, inside the game's
//! scripts.
//!
//! Some of these take more than one frame (a person is made a few frames after it's asked for; control
//! moves to another person over a few more). They run as jobs on a fiber of our own, switched to from the
//! script frame ([`run_jobs`]) and back at each wait, the way ViceHook runs its plugin scripts and Kerosene
//! its jobs: so each one reads as the steps it takes.
//!
//! How things are made, from ViceHook (`src/spawn.cpp`, `docs/SPAWNING.md`, MIT) and Kerosene
//! (`src/spawn.cpp`, `src/game.cpp`, `src/weapons.cpp`, `src/bodyguards.cpp`, `src/animations.cpp`, MIT),
//! both for this 1.0.2.1 build: the game makes people, vehicles and objects through "async" commands that
//! give back a task, not the person. A task needs the type number ("token") the calling script program
//! uses for that kind of task, found by its type's hash in the program's type table; the program is
//! found through the game's thread block (the game's TLS slot, looked for as Kerosene does, as VIctory
//! layers move it). The task is held with the engine's own strong-handle helper until it's done (status 5),
//! then the made person is at its +0x28 and the hold is let go (letting go earlier broke the script heap in
//! ViceHook's tests, so a task that doesn't finish is left held). Weapons are inventory items for the story
//! characters, given through the item give command the same way.
//!
//! Becoming someone (Kerosene's model changer): a person is made where the player stands, shown (made
//! people start hidden), control moves to them (the "change the player's character" command), they are put
//! where the player was, and the story character is kept hidden, frozen and without collision under them,
//! never deleted, so "Back to my character" brings them back.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::super::{anims, people, weapons};

// OdysseyVI 1.1.3B46: multiplayer (the other players drawn as people, made as jobs here).
#[path = "trainer_net.rs"]
pub(crate) mod net;
// OdysseyVI 1.1.3B53: relationship and criminal status, freeze everyone and riot, the wardrobe.
#[path = "trainer_story.rs"]
pub(crate) mod story;
use super::{
    Thing, V3, b, call, cells, f, float, i, int, is, log, me, offset, position, put, read_bytes, read_u32,
    set, set_f, set_status, thing, v3, vehicle_of, with, yes,
};

/// The commands used here, by their numbers (from ViceHook's NativeDB and Kerosene; each checked against the
/// executable's own code: it is there and reads the arguments given).
mod id {
    pub const CREATE_PERSON: u64 = 0x84FA_C91E_D5FE_7B56; // async: (model, position, heading, ... token) -> task
    pub const CREATE_VEHICLE: u64 = 0xE964_9529_58DE_F7B3; // async: (56-byte block of model, position, heading..., token) -> task
    pub const GIVE_ITEM: u64 = 0xF6B9_0B9A_3B4F_8493; // async: (person, 48-byte item block, cancel, token) -> task
    pub const BECOME: u64 = 0x0AB7_68C9_0340_657C; // (player, person, bool, bool, bool) -> bool
    pub const REQUEST_MODEL: u64 = 0x9DB9_03CF_05D7_01C5; // (model, bool)
    pub const MODEL_LOADED: u64 = 0x622A_2E49_ED7C_4747; // (model) -> bool
    pub const MODEL_DONE: u64 = 0xD742_B065_B526_9106; // (model): no longer needed
    pub const IS_PERSON_MODEL: u64 = 0x292E_8225_3C0F_6216; // (model) -> bool
    pub const EXISTS: u64 = 0xD1F0_E988_2BD4_2914; // (entity) -> bool
    pub const IS_A_PERSON: u64 = 0xD225_B15A_307E_896E; // (entity) -> bool
    pub const IS_A_VEHICLE: u64 = 0xA033_13B3_3C26_950B; // (entity) -> bool
    pub const IS_A_PLAYER: u64 = 0x7393_4974_EDAC_B3CB; // (person) -> bool
    pub const HEADING: u64 = 0x91D0_AAF8_3DCF_226A; // (entity) -> float (radians)
    pub const SET_HEADING: u64 = 0xBA3B_9AE4_30D4_63F9; // (entity, float)
    pub const HEALTH: u64 = 0x158C_3F08_7DC9_7878; // (entity) -> int
    pub const SET_MAX_HEALTH: u64 = 0x7A68_274A_E991_8309; // (entity, int)
    pub const MAX_HEALTH: u64 = 0x92E8_F3C3_EA28_A89F; // (entity, bool) -> int
    pub const KEEP: u64 = 0xF7D1_A791_23E6_3D77; // (entity, bool, bool): a mission entity, kept
    pub const DELETE_PERSON: u64 = 0x066C_9A3A_33F1_0EBF; // (*entity)
    pub const DELETE_VEHICLE: u64 = 0x73B5_8F07_1DF5_6F62; // (*entity)
    pub const DELETE_ENTITY: u64 = 0x42E6_5B68_B32C_7387; // (*entity)
    pub const IN_SEAT: u64 = 0x8F49_AC99_44BF_22DD; // (vehicle, seat) -> person
    pub const IS_VISIBLE: u64 = 0x805B_FB35_0036_9134; // (entity) -> bool
    pub const IS_DEAD: u64 = 0x18AF_B445_82A4_E077; // (entity) -> bool
    pub const SET_POSITION_EXACT: u64 = 0x53E2_5C7A_DC65_CCAE; // (entity, position, bool, bool, bool, float)
    pub const CLOSEST_PERSON: u64 = 0x5880_7E9B_3CC5_4789; // (position, float, bool, bool, *entity, bool x4) -> bool
    pub const IS_MISSION_ENTITY: u64 = 0xB24B_442E_EC7E_6F09; // (entity) -> bool
    pub const IS_HUMAN: u64 = 0x566D_8862_467F_F9E2; // (person) -> bool
    pub const IS_WEAPON: u64 = 0xA30C_CB4C_6C83_8EE9; // (weapon) -> bool
    pub const HAS_WEAPON: u64 = 0x770B_D743_7213_4FD0; // (person, weapon, int, bool) -> bool
    pub const AMMO_TYPE: u64 = 0xCD94_608B_8015_2C74; // (person, weapon) -> ammo type
    pub const MAX_AMMO: u64 = 0x85DF_36CC_23E9_EDD3; // (person, *int, weapon) -> bool
    pub const SET_AMMO: u64 = 0xEE18_9281_A02E_1E0F; // (person, ammo type, int, int)
    pub const HOLD_WEAPON: u64 = 0xAB68_83F3_5209_6D4D; // (person, weapon, bool, int, bool, bool, int)
    pub const WEAPON_GROUP: u64 = 0xAE66_00DA_1235_EB35; // (weapon) -> group name hash
    pub const REFILL: u64 = 0x543F_AA0B_F5D5_4848; // (person) -> bool
    pub const WEAPON_SET: u64 = 0x338D_A2FB_7665_FB50; // (person, set name hash, "loadout" hash)
    pub const SIDE: u64 = 0x9D26_A0FB_8242_2FB7; // (person) -> relationship group hash
    pub const SET_SIDE: u64 = 0x7D62_226D_37F5_8B53; // (person, hash)
    pub const GROUP_OF: u64 = 0x4B18_598A_0E9D_1ECC; // (person) -> group
    pub const JOIN_GROUP: u64 = 0x9A24_CE4A_60CB_7F01; // (person, group)
    pub const GROUP_TELEPORT: u64 = 0x4C0D_B9B8_D1D0_BDBF; // (person, group, bool)
    pub const ACCURACY: u64 = 0xE2B6_2149_8510_47A3; // (person, int)
    pub const SEAT_FREE: u64 = 0x355B_131B_1FAD_3E4E; // (vehicle, seat) -> bool
    pub const INTO_VEHICLE: u64 = 0x61E3_F9C2_08A4_F29D; // (person, vehicle, seat)
    pub const SCENARIO: u64 = 0xEDD6_EAB0_ADB4_ABC9; // (person, scenario, int, bool, int, float, bool)
    pub const CLEAR_TASKS: u64 = 0xE950_0D32_1E10_C3ED; // (person, bool, bool)
    pub const ON_FOOT: u64 = 0x4C80_A64D_FE01_1982; // (person) -> bool
    pub const IN_AIR: u64 = 0xB68D_FF49_7791_C813; // (entity) -> bool
    pub const RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688; // (person) -> bool
    pub const SWIMMING: u64 = 0xED6A_4B3D_621C_D89C; // (person) -> bool
    pub const CLIMBING: u64 = 0xB740_19DC_AC17_34B0; // (person) -> bool
    pub const FALLING: u64 = 0x0E3B_205C_046D_5EFD; // (person) -> bool
    pub const SPRINTING: u64 = 0xD3F0_3E97_A81B_A832; // (person) -> bool
    pub const RUNNING: u64 = 0xE890_D75D_3AD7_9003; // (person) -> bool
    pub const WALKING: u64 = 0xD464_F8E5_21B3_E7B4; // (person) -> bool
    pub const PUSH: u64 = 0xCCC0_F63B_0EA1_70A2; // (entity, int, vector, vector, int, bool x5)
    /// OdysseyVI 1.1.3B45: the parked-car makers in a box on or off.
    pub const CAR_MAKERS_IN_AREA: u64 = 0x62AF_3F33_444E_CB04; // (corner, corner, bool, bool)
    pub const CLOSEST_VEHICLE: u64 = 0xC9BA_E7E4_AD0B_A2FC; // (position, float, model, int) -> vehicle

    /// Every number above, for the check that they are all in the executable.
    pub const ALL: [u64; 59] = [
        CREATE_VEHICLE, CREATE_PERSON, GIVE_ITEM, BECOME, REQUEST_MODEL, MODEL_LOADED, MODEL_DONE, IS_PERSON_MODEL, EXISTS,
        IS_A_PERSON, IS_A_VEHICLE, IS_A_PLAYER, HEADING, SET_HEADING, HEALTH, SET_MAX_HEALTH, MAX_HEALTH, KEEP,
        DELETE_PERSON, DELETE_VEHICLE, DELETE_ENTITY, IN_SEAT, IS_VISIBLE, IS_DEAD, SET_POSITION_EXACT,
        CLOSEST_PERSON, IS_MISSION_ENTITY, IS_HUMAN, IS_WEAPON, HAS_WEAPON, AMMO_TYPE, MAX_AMMO, SET_AMMO,
        HOLD_WEAPON, WEAPON_GROUP, REFILL, WEAPON_SET, SIDE, SET_SIDE, GROUP_OF, JOIN_GROUP, GROUP_TELEPORT,
        ACCURACY, SEAT_FREE, INTO_VEHICLE, SCENARIO, CLEAR_TASKS, ON_FOOT, IN_AIR, RAGDOLL, SWIMMING, CLIMBING,
        FALLING, SPRINTING, RUNNING, WALKING, PUSH, CAR_MAKERS_IN_AREA, CLOSEST_VEHICLE,
    ];
}

// ---------------------------------------------------------------------------------------------------------
// Jobs: the steps of something that takes frames, on our fiber.

/// Something the menu asked for that takes more than one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Job {
    /// Make the person of this number in [`people::PEOPLE`] in front of the player.
    Spawn(u16),
    /// Become the person of this number in [`people::PEOPLE`].
    Become(u16),
    /// Back to the story character after becoming someone.
    Restore,
    /// Take over the other story character.
    SwitchOther,
    /// Take over the nearest person (not a story or mission one).
    BecomeNearest,
    /// Delete the people the menu made (not bodyguards).
    DeleteSpawned,
    /// Give the weapon with this hash, and hold it.
    Give(u32),
    /// Give every weapon of this game.
    GiveAll,
    /// Fill the ammo of every weapon the player has.
    Refill,
    /// Hire this many bodyguards.
    Hire(u8),
    Dismiss,
    /// Play the animation of this number in [`anims::ANIMATIONS`].
    Animate(u16),
    StopAnimation,
    /// OdysseyVI 1.1.3B45: count the cars around the player out to 400 m (to tell whether the far-away
    /// ones are real cars or only drawn).
    FindFarCars,
    /// OdysseyVI 1.1.3B46: draw the other player of this number.
    Avatar(u16),
    /// OdysseyVI 1.1.3B47: make the vehicle the other player of this number drives.
    AvatarVehicle(u16),
    /// OdysseyVI 1.1.3B51: put the other player of this number's weapon in their person's hands.
    AvatarWeapon(u16),
    /// OdysseyVI 1.1.3B51: make the next thing another player spawned.
    RemoteSpawn,
    /// 1.1.3B60: a copy of another player's world thing (a car or a person).
    WorldCopy,
    /// OdysseyVI 1.1.3B55: make one of the bodyguards of the other player of this number.
    AvatarGuard(u16),
    /// OdysseyVI 1.1.3B53: the wardrobe: read it, put a piece on (true) or off, take everything off, save
    /// what's worn as outfit 1-3, change into outfit 0-3, back to the story outfit.
    WardrobeRead,
    Wear(u32, bool),
    TakeOffAll,
    SaveOutfit(u8),
    WearOutfit(u8),
    StoryOutfit,
}

static JOBS: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());
/// A job is on the fiber (running or waiting).
static BUSY: AtomicBool = AtomicBool::new(false);
static JOB_FIBER: AtomicUsize = AtomicUsize::new(0);
static TICK_FIBER: AtomicUsize = AtomicUsize::new(0);
static FIBER_BROKEN: AtomicBool = AtomicBool::new(false);

/// Asks for a job (from the menu); what to tell the user.
pub(crate) fn post(job: Job) -> String {
    if super::STATE.load(Ordering::Relaxed) == super::OFF {
        return "Off: turned off in the launcher, or not found in this game".into();
    }
    let mut q = JOBS.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() >= 8 {
        return "Busy: wait for the last ones to finish".into();
    }
    q.push_back(job);
    if BUSY.load(Ordering::Relaxed) || q.len() > 1 { "Queued: after the one running".into() } else { "Working on it…".into() }
}

/// Whether a job is running or waiting.
pub(crate) fn busy() -> bool {
    BUSY.load(Ordering::Relaxed) || !JOBS.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
}

/// The fiber running now on this thread, the thread made one first if it isn't.
fn current_fiber() -> usize {
    use windows_sys::Win32::System::Threading::{ConvertThreadToFiber, IsThreadAFiber};
    // SAFETY: plain queries of this thread; a thread that isn't a fiber is made one (as ViceHook does).
    unsafe {
        if IsThreadAFiber() == 0 {
            return ConvertThreadToFiber(std::ptr::null()) as usize;
        }
        let fiber: usize;
        // The thread's current fiber, as GetCurrentFiber reads it (its TEB's FiberData).
        std::arch::asm!("mov {}, gs:[0x20]", out(reg) fiber, options(nostack, readonly, preserves_flags));
        fiber
    }
}

/// From the script frame: runs the job fiber until its next wait, if there's a job.
pub(super) fn run_jobs() {
    use windows_sys::Win32::System::Threading::{CreateFiber, SwitchToFiber};
    if FIBER_BROKEN.load(Ordering::Relaxed) || !busy() {
        return;
    }
    let here = current_fiber();
    if here == 0 {
        FIBER_BROKEN.store(true, Ordering::Relaxed);
        log("jobs: this thread couldn't run fibers; the jobs stop");
        return;
    }
    TICK_FIBER.store(here, Ordering::Relaxed);
    let mut job = JOB_FIBER.load(Ordering::Relaxed);
    if job == 0 {
        // SAFETY: a new fiber of ours, 1 MB of stack, starting in `job_main`.
        job = unsafe { CreateFiber(1 << 20, Some(job_main), std::ptr::null()) } as usize;
        if job == 0 {
            FIBER_BROKEN.store(true, Ordering::Relaxed);
            log("jobs: no fiber could be made; the jobs stop");
            return;
        }
        JOB_FIBER.store(job, Ordering::Relaxed);
    }
    // SAFETY: our job fiber, not running anywhere (it only runs between this switch and its yield back).
    unsafe { SwitchToFiber(job as *const c_void) };
}

/// The job fiber: each job in turn, then back to the script frame.
unsafe extern "system" fn job_main(_: *mut c_void) {
    loop {
        let next = JOBS.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
        if let Some(job) = next {
            BUSY.store(true, Ordering::Relaxed);
            let line = catch_unwind(AssertUnwindSafe(|| run(job))).unwrap_or_else(|_| "That went wrong (see log.txt)".into());
            if !line.is_empty() {
                log(&format!("job {job:?}: {line}"));
                set_status(&line);
            }
            BUSY.store(false, Ordering::Relaxed);
        }
        yield_now();
    }
}

/// Back to the script frame; on again next frame.
fn yield_now() {
    use windows_sys::Win32::System::Threading::SwitchToFiber;
    let tick = TICK_FIBER.load(Ordering::Relaxed);
    // SAFETY: the script frame's fiber, which switched to this one and waits for it.
    unsafe { SwitchToFiber(tick as *const c_void) };
}

/// Waits this long (whole frames, at least one). Only from a job.
fn wait_ms(ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    loop {
        yield_now();
        if Instant::now() >= until {
            break;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Making things: the game's TLS block, its script program, the task's type token, the hold.

/// The engine's strong-handle helpers (holder, object) and (holder), at these offsets in 1.0.2.1, checked by
/// their first bytes and the image's build stamp before use.
const PIN: usize = 0x381_A110;
const UNPIN: usize = 0x205_D410;
const PIN_BYTES: [u8; 13] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38];
const UNPIN_BYTES: [u8; 13] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28];
/// The Xbox 1.0.2.1 executable's build stamp.
const BUILD: u32 = 1_794_606_036;
/// The task types' hashes (the same in every program).
const PERSON_TASK: u64 = 0x50C4_00F3_3D4A_0D55;
const VEHICLE_TASK: u64 = 0xB160_382E_3F59_FF92;
/// The frames a made thing is waited for.
const MAKE_FRAMES: u32 = 300;

/// Where the game's image is, once checked to be 1.0.2.1 with the helpers where they should be; 0: not.
static CHECKED: AtomicUsize = AtomicUsize::new(0);
static IMAGE_END: AtomicUsize = AtomicUsize::new(0);
/// The game's TLS slot (VIctory layers move it; Kerosene found 33 where ViceHook assumed 16).
static SLOT: AtomicUsize = AtomicUsize::new(usize::MAX);

fn image() -> Option<(usize, usize)> {
    let base = CHECKED.load(Ordering::Relaxed);
    if base != 0 {
        return Some((base, IMAGE_END.load(Ordering::Relaxed)));
    }
    let base = super::BASE.load(Ordering::Relaxed);
    if base == 0 {
        return None;
    }
    let nt = base + read_u32(base + 0x3C)? as usize;
    let stamp = read_u32(nt + 8)?;
    let size = read_u32(nt + 24 + 56)? as usize;
    let (mut pin, mut unpin) = ([0u8; 13], [0u8; 13]);
    if stamp != BUILD || !read_bytes(base + PIN, &mut pin) || !read_bytes(base + UNPIN, &mut unpin) || pin != PIN_BYTES || unpin != UNPIN_BYTES {
        log(&format!("making things: not the 1.0.2.1 game (build {stamp}) or its helpers moved; off"));
        return None;
    }
    IMAGE_END.store(base + size, Ordering::Relaxed);
    CHECKED.store(base, Ordering::Relaxed);
    Some((base, base + size))
}

fn in_image(p: usize) -> bool {
    image().is_some_and(|(lo, hi)| (lo..hi).contains(&p))
}

fn read_u64(at: usize) -> usize {
    let mut b = [0u8; 8];
    if at < 0x10000 || !read_bytes(at, &mut b) {
        return 0;
    }
    u64::from_le_bytes(b) as usize
}

/// This OS thread's TLS slot array (`gs:[0x58]`).
fn tls() -> usize {
    let at: usize;
    // SAFETY: reads this thread's TEB field.
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) at, options(nostack, readonly, preserves_flags)) };
    at
}

fn block_at(slot: usize) -> usize {
    read_u64(tls() + slot * 8)
}

/// The script program the game's task builder would use, through TLS slot `slot`; 0 if that isn't it.
fn program_via(slot: usize) -> usize {
    let block = block_at(slot);
    let ctx = if block != 0 { read_u64(block + 0x1478) } else { 0 };
    let vtable = if ctx != 0 { read_u64(ctx) } else { 0 };
    if vtable == 0 || !in_image(vtable) {
        return 0;
    }
    let get = read_u64(vtable + 0x20);
    if get == 0 || !in_image(get) {
        return 0;
    }
    // SAFETY: the script context's own function (its fourth), in the game's code, as the task builder calls it.
    let program = unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn(usize) -> usize>(get)(ctx) };
    let count = if program != 0 { read_u32(program + 0x144).unwrap_or(0) } else { 0 };
    let mut probe = [0u8; 24];
    if (1..=64).contains(&count) && read_bytes(read_u64(program + 0x148), &mut probe) { program } else { 0 }
}

fn current_program() -> usize {
    let slot = SLOT.load(Ordering::Relaxed);
    if slot != usize::MAX {
        let p = program_via(slot);
        if p != 0 {
            return p;
        }
    }
    for k in 0..128 {
        let p = program_via(k);
        if p != 0 {
            if k != slot {
                log(&format!("making things: the game's TLS slot is {k}"));
            }
            SLOT.store(k, Ordering::Relaxed);
            return p;
        }
    }
    0
}

/// The program's token for the task type `hash`: its type ranges (24-byte entries at +0x148, count at
/// +0x144: records* at [entry]+0x30, first token at +0x10, end at +0x14), each 136-byte record's type hash at +0x10.
fn token_for(program: usize, hash: u64) -> Option<u32> {
    static CACHE: Mutex<Vec<(usize, u64, u32)>> = Mutex::new(Vec::new());
    if let Some(&(_, _, t)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|c| c.0 == program && c.1 == hash) {
        return Some(t);
    }
    let table = read_u64(program + 0x148);
    let count = read_u32(program + 0x144)?.min(64) as usize;
    let mut chunk = vec![0u8; 1024 * 136];
    for n in 0..count {
        let entry = table + n * 24;
        let records = read_u64(read_u64(entry) + 0x30);
        let (first, end) = (read_u32(entry + 0x10)?, read_u32(entry + 0x14)?);
        if records == 0 || end <= first || end - first > 200_000 {
            continue;
        }
        let mut at = first;
        while at < end {
            let k = (end - at).min(1024) as usize;
            let bytes = &mut chunk[..k * 136];
            if !read_bytes(records + (at - first) as usize * 136, bytes) {
                break;
            }
            for t in 0..k {
                let got = u64::from_le_bytes(bytes[t * 136 + 0x10..t * 136 + 0x18].try_into().unwrap_or_default());
                if got == hash {
                    let token = at + t as u32;
                    CACHE.lock().unwrap_or_else(|e| e.into_inner()).push((program, hash, token));
                    return Some(token);
                }
            }
            at += k as u32;
        }
    }
    None
}

/// Where a strong handle's object is now (the collector moves them): heap context [block + 0x1470], its
/// slots at +0x1610, stride at +0x161C, each slot `object | 1 << 56`.
fn resolve(handle: u32) -> usize {
    let block = block_at(SLOT.load(Ordering::Relaxed));
    let heap = if block != 0 { read_u64(block + 0x1470) } else { 0 };
    if heap == 0 {
        return 0;
    }
    let slots = read_u64(heap + 0x1610);
    let stride = read_u32(heap + 0x161C).unwrap_or(0) as usize;
    if slots == 0 || stride == 0 {
        return 0;
    }
    read_u64(slots + ((handle >> 4) & 0xFF_FFFF) as usize * stride) & 0x00FF_FFFF_FFFF_FFFF
}

fn pin(holder: &mut [u64; 4], task: usize) {
    let Some((base, _)) = image() else { return };
    // SAFETY: the engine's own helper (checked above), with a holder of ours and the task it gave.
    unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn(*mut u64, usize)>(base + PIN)(holder.as_mut_ptr(), task) };
}

fn unpin(holder: &mut [u64; 4]) {
    let Some((base, _)) = image() else { return };
    // SAFETY: as `pin`, with the holder it filled.
    unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn(*mut u64, usize)>(base + UNPIN)(holder.as_mut_ptr(), 0) };
}

/// Holds `task` until it's done; what it made (the 16-byte reference at +0x28). Only from a job.
fn finish(task: usize, frames: u32) -> Result<Thing, String> {
    let mut probe = [0u8; 0x40];
    if !read_bytes(task, &mut probe) {
        return Err("the game gave no task".into());
    }
    let mut holder = [0u64; 4];
    pin(&mut holder, task);
    let handle = holder[0] as u32;
    if handle == 0 {
        return Err("the task couldn't be held".into());
    }
    for _ in 0..frames {
        let at = resolve(handle);
        let mut q = [0u8; 0x40];
        if at != 0 && read_bytes(at, &mut q) {
            let cell = |n: usize| u64::from_le_bytes(q[n * 8..n * 8 + 8].try_into().unwrap_or_default());
            if (cell(2) >> 16) & 0xFF == 5 {
                unpin(&mut holder);
                if cell(4) != 0 {
                    return Err("the game refused it".into());
                }
                let made = [cell(5), cell(6)];
                return if is(made) { Ok(made) } else { Err("the task finished with nothing made".into()) };
            }
        }
        yield_now();
    }
    // A running task must not be let go (that broke the script heap in ViceHook's tests): it stays held.
    log("making things: a task wasn't done in time; left held");
    Err("the game didn't finish making it in time".into())
}

/// Makes a person of `model` at `at`, facing `heading` (radians). Only from a job.
fn make_person(model: u64, at: V3, heading: f32) -> Result<Thing, String> {
    image().ok_or("making people needs the 1.0.2.1 game")?;
    let program = current_program();
    if program == 0 {
        return Err("no script program found".into());
    }
    let token = token_for(program, PERSON_TASK).ok_or("this script program makes no people")?;
    // As the game's own calls: model, position, heading, true, false, true, (unread), 0, -15793149, true,
    // 0, 0, type token (ViceHook).
    let [p0, p1] = cells(at);
    let r = call(id::CREATE_PERSON, &[model, p0, p1, f(heading), 1, 0, 1, 0, 0, i(-15_793_149), 1, 0, 0, u64::from(token)]);
    let made = finish(r[0] as usize, MAKE_FRAMES)?;
    // Made people start hidden.
    set(super::id::VISIBLE, made, true);
    Ok(made)
}

/// Makes a vehicle of `model` at `at`, facing `heading` (radians). Only from a job (OdysseyVI 1.1.3B47).
/// ViceHook's block, as Kerosene builds it: model at +0x00, -1 at +0x1C, position at +0x20, heading at
/// +0x30, flags 0x10100 at +0x38, -1.0 at +0x54; then the cancel token (0) and the type token.
pub(super) fn make_vehicle(model: u64, at: V3, heading: f32) -> Result<Thing, String> {
    image().ok_or("making vehicles needs the 1.0.2.1 game")?;
    let program = current_program();
    if program == 0 {
        return Err("no script program found".into());
    }
    let token = token_for(program, VEHICLE_TASK).ok_or("this script program makes no vehicles")?;
    let mut c = [0u64; 14];
    c[0] = model;
    c[3] = 0xFFFF_FFFF_0000_0000;
    c[4] = u64::from(at.x.to_bits()) | u64::from(at.y.to_bits()) << 32;
    c[5] = u64::from(at.z.to_bits());
    c[6] = u64::from(heading.to_bits());
    c[7] = 0x10100;
    c[10] = 0xBF80_0000_0000_0000;
    c[13] = u64::from(token);
    // 1.1.3B62: let through No traffic while it's made (and only then).
    struct Making;
    impl Drop for Making {
        fn drop(&mut self) {
            crate::trainer::OURS_MAKING.fetch_sub(1, Ordering::Relaxed);
        }
    }
    crate::trainer::OURS_MAKING.fetch_add(1, Ordering::Relaxed);
    let making = Making;
    let r = call(id::CREATE_VEHICLE, &c);
    let made = finish(r[0] as usize, MAKE_FRAMES);
    drop(making);
    let made = made?;
    set(super::id::VISIBLE, made, true);
    Ok(made)
}

/// Gives `person` an inventory item (a weapon), `count` of it; whether the game took it. Only from a job.
fn give_item(person: Thing, item: u32, count: i32) -> Result<(), String> {
    image().ok_or("giving needs the 1.0.2.1 game")?;
    let program = current_program();
    if program == 0 {
        return Err("no script program found".into());
    }
    // The give reports through the vehicle-made task type (Kerosene, tried in game).
    let token = token_for(program, VEHICLE_TASK).ok_or("no task type for the give")?;
    // The item block as the scripts fill it: +0x10 item, +0x18 count | -1 << 32, +0x24 "DEFAULT", +0x28 1.
    let block = [0, 0, u64::from(item), u64::from(count as u32) | 0xFFFF_FFFF << 32, 0xE4DF_46D5 << 32, 1];
    let mut args = with(person, &block);
    args.extend_from_slice(&[0, u64::from(token)]);
    let task = call(id::GIVE_ITEM, &args)[0] as usize;
    let mut probe = [0u8; 0x40];
    if !read_bytes(task, &mut probe) {
        return Err("no task came back".into());
    }
    let mut holder = [0u64; 4];
    pin(&mut holder, task);
    let handle = holder[0] as u32;
    if handle == 0 {
        return Ok(());
    }
    for _ in 0..90 {
        let at = resolve(handle);
        let mut q = [0u8; 0x18];
        let status = if at != 0 && read_bytes(at, &mut q) { (u64::from_le_bytes(q[0x10..0x18].try_into().unwrap_or_default()) >> 16) & 0xFF } else { 0 };
        if status >= 5 {
            unpin(&mut holder);
            return if status == 5 { Ok(()) } else { Err(format!("the game answered {status}")) };
        }
        yield_now();
    }
    Err("the give didn't finish in time".into())
}

// ---------------------------------------------------------------------------------------------------------
// People.

fn exists(t: Thing) -> bool {
    is(t) && yes(call(id::EXISTS, &with(t, &[])))
}

fn heading(t: Thing) -> f32 {
    float(call(id::HEADING, &with(t, &[])))
}

fn load_model(model: u64, ms: u64) -> bool {
    let until = Instant::now() + Duration::from_millis(ms);
    loop {
        call(id::REQUEST_MODEL, &[model, b(false)]);
        if yes(call(id::MODEL_LOADED, &[model])) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        wait_ms(50);
    }
}

fn model_done(model: u64) {
    call(id::MODEL_DONE, &[model]);
}

/// Removes an entity the menu made or borrowed (never the player).
fn delete(t: Thing) -> bool {
    if !exists(t) {
        return true;
    }
    if t == me() {
        return false;
    }
    call(id::KEEP, &with(t, &[b(true), b(true)]));
    let mut r: Thing = t;
    let which = if yes(call(id::IS_A_PERSON, &with(t, &[]))) {
        id::DELETE_PERSON
    } else if yes(call(id::IS_A_VEHICLE, &with(t, &[]))) {
        id::DELETE_VEHICLE
    } else {
        id::DELETE_ENTITY
    };
    call(which, &[r.as_mut_ptr() as u64]);
    if exists(t) {
        r = t;
        call(id::DELETE_ENTITY, &[r.as_mut_ptr() as u64]);
    }
    !exists(t)
}

/// The seat `person` sits in in `v` (-1 the driver's), or -2.
fn seat_of(person: Thing, v: Thing) -> i32 {
    if !exists(v) {
        return -2;
    }
    (-1..16).find(|&s| thing(call(id::IN_SEAT, &with(v, &[i(s)]))) == person).unwrap_or(-2)
}

fn hide(p: Thing, hidden: bool) {
    set(super::id::VISIBLE, p, !hidden);
    call(super::id::COLLISION, &with(p, &[b(!hidden), b(!hidden), b(false)]));
    set(super::id::FREEZE, p, hidden);
    set(super::id::INVINCIBLE, p, hidden);
}

/// Moves the player's control (and the camera) to `p`. Only from a job.
fn take_control(p: Thing) -> bool {
    let player = int(call(super::id::PLAYER_NUMBER, &[]));
    // (player, person, true, false, false), as Kerosene.
    call(id::BECOME, &[i(player), p[0], p[1], b(true), b(false), b(false)]);
    for _ in 0..30 {
        if me() == p {
            return true;
        }
        wait_ms(50);
    }
    me() == p
}

fn place_like(p: Thing, at: V3, facing: f32, vehicle: Thing, seat: i32) {
    if seat >= -1 && exists(vehicle) {
        call(id::INTO_VEHICLE, &[p[0], p[1], vehicle[0], vehicle[1], i(seat)]);
    } else {
        put(p, at);
        set_f(id::SET_HEADING, p, facing);
    }
}

/// The story character while the player is someone else.
static ORIGINAL: Mutex<Option<Thing>> = Mutex::new(None);
/// People the menu made (to delete), and bodyguards.
static MADE: Mutex<Vec<Thing>> = Mutex::new(Vec::new());
static GUARDS: Mutex<Vec<Thing>> = Mutex::new(Vec::new());

fn original() -> Option<Thing> {
    *ORIGINAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_original(t: Option<Thing>) {
    *ORIGINAL.lock().unwrap_or_else(|e| e.into_inner()) = t;
}

/// Whether the player is someone else now.
pub(crate) fn transformed() -> bool {
    original().is_some()
}

fn person_entry(n: u16) -> Option<(u64, String)> {
    people::PEOPLE.get(usize::from(n)).map(|&(key, model, _)| (key, pretty(model)))
}

/// A model name as words: `s_m_y_cop_01` -> "S M Y Cop 01" (Kerosene's).
pub(crate) fn pretty(model: &str) -> String {
    model
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|first| first.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn spawn_person(n: u16) -> String {
    let Some((model, name)) = person_entry(n) else { return "Not in the list".into() };
    if !yes(call(id::IS_PERSON_MODEL, &[model])) {
        return format!("{name}: not a person in this game");
    }
    if !load_model(model, 8000) {
        log(&format!("spawn {name}: its model didn't say it loaded; making it anyway"));
    }
    let me = me();
    let at = offset(me, v3(0.0, 3.0, 0.0));
    // Facing the player.
    let made = make_person(model, at, heading(me) + std::f32::consts::PI);
    model_done(model);
    match made {
        Ok(p) => {
            call(id::KEEP, &with(p, &[b(true), b(true)]));
            MADE.lock().unwrap_or_else(|e| e.into_inner()).push(p);
            // OdysseyVI 1.1.3B51: the multiplayer room makes one there too.
            net::tell_spawn(net::proto::SPAWN_PERSON, model, at, heading(me) + std::f32::consts::PI);
            format!("{name} spawned")
        }
        Err(why) => format!("{name}: {why}"),
    }
}

fn become_model(n: u16) -> String {
    let Some((model, name)) = person_entry(n) else { return "Not in the list".into() };
    if !yes(call(id::IS_PERSON_MODEL, &[model])) {
        return format!("{name}: not a person in this game");
    }
    let cur = me();
    if let Some(orig) = original().filter(|&o| exists(o) && o != cur)
        && call(super::id::MODEL, &with(orig, &[]))[0] == model
    {
        return restore();
    }
    if !load_model(model, 8000) {
        log(&format!("become {name}: its model didn't say it loaded; making it anyway"));
    }
    let (at, facing) = (position(cur), heading(cur));
    let vehicle = vehicle_of(cur);
    let seat = seat_of(cur, vehicle);
    let health = int(call(id::HEALTH, &with(cur, &[])));
    // A little above, so it isn't made inside the player; put exactly in place after the switch.
    let made = make_person(model, v3(at.x, at.y, at.z + 0.5), facing);
    model_done(model);
    let np = match made {
        Ok(p) if exists(p) => p,
        Ok(_) => return format!("{name}: it wasn't there once made"),
        Err(why) => return format!("{name}: {why}"),
    };
    call(id::KEEP, &with(np, &[b(true), b(true)]));
    let first = original().is_none_or(|o| !exists(o));
    if first {
        set_original(Some(cur));
    }
    if !take_control(np) {
        delete(np);
        if first {
            set_original(None);
        }
        return format!("{name}: control didn't move to them");
    }
    // Free the spot: the story character hidden, an earlier stand-in deleted.
    if Some(cur) == original() {
        hide(cur, true);
    } else {
        delete(cur);
    }
    place_like(np, at, facing, vehicle, seat);
    set(super::id::VISIBLE, np, true);
    if health > 0 {
        let max = int(call(id::MAX_HEALTH, &with(np, &[b(false)])));
        call(super::id::SET_HEALTH, &with(np, &[i(health.max(max)), 0, 0, b(false), b(false)]));
    }
    format!("You're {name} now (Back to my character undoes it)")
}

fn restore() -> String {
    let Some(orig) = original() else { return "You're your own character already".into() };
    let cur = me();
    if cur == orig {
        hide(orig, false);
        set_original(None);
        return "Back to your character".into();
    }
    if !exists(orig) {
        set_original(None);
        return "Your story character is gone (the game dropped it): reload your save".into();
    }
    let (at, facing) = (position(cur), heading(cur));
    let vehicle = vehicle_of(cur);
    let seat = seat_of(cur, vehicle);
    hide(orig, false);
    put(orig, at);
    set_f(id::SET_HEADING, orig, facing);
    if !take_control(orig) {
        hide(orig, true);
        return "Control didn't come back: try again".into();
    }
    delete(cur);
    if seat >= -1 {
        place_like(orig, at, facing, vehicle, seat);
    }
    set(super::id::VISIBLE, orig, true);
    set_original(None);
    "Back to your character".into()
}

fn switch_other() -> String {
    if transformed() {
        return "Go back to your character first".into();
    }
    let other = thing(call(super::id::OTHER_CHARACTER, &[]));
    if !exists(other) {
        return "The other character isn't around".into();
    }
    let at = position(other);
    if !(-100.0..3000.0).contains(&at.z) {
        return "The other character is off the map just now".into();
    }
    if take_control(other) { "You're the other character now".into() } else { "Control didn't move: try again".into() }
}

/// The nearest person that isn't the player, a story or mission character, or the story character kept hidden.
fn nearest_person(me: Thing, radius: f32) -> Option<Thing> {
    let here = position(me);
    let orig = original();
    let mut best: Option<(Thing, f32)> = None;
    // The closest person to nine points around the player (Kerosene's ring).
    for k in -1..8 {
        let mut p = here;
        if k >= 0 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            p.x += radius * 0.6 * a.cos();
            p.y += radius * 0.6 * a.sin();
        }
        let mut found: Thing = [0, 0];
        let [p0, p1] = cells(p);
        let ok = yes(call(id::CLOSEST_PERSON, &[p0, p1, f(radius * 0.5), b(true), b(true), found.as_mut_ptr() as u64, 0, 0, 0, 0]));
        if !ok || !exists(found) || found == me || Some(found) == orig {
            continue;
        }
        let person = with(found, &[]);
        if !yes(call(id::IS_A_PERSON, &person))
            || yes(call(id::IS_A_PLAYER, &person))
            || yes(call(id::IS_MISSION_ENTITY, &person))
            || !yes(call(id::IS_HUMAN, &person))
            || yes(call(id::IS_DEAD, &person))
        {
            continue;
        }
        let at = position(found);
        let d = ((at.x - here.x).powi(2) + (at.y - here.y).powi(2) + (at.z - here.z).powi(2)).sqrt();
        if d <= radius && best.is_none_or(|(_, least)| d < least) {
            best = Some((found, d));
        }
    }
    best.map(|(t, _)| t)
}

fn become_nearest() -> String {
    let cur = me();
    let Some(np) = nearest_person(cur, 25.0) else { return "No one suitable within 25 m".into() };
    call(id::KEEP, &with(np, &[b(true), b(true)]));
    let first = original().is_none_or(|o| !exists(o));
    if first {
        set_original(Some(cur));
    }
    if !take_control(np) {
        if first {
            set_original(None);
        }
        return "Control didn't move to them".into();
    }
    if Some(cur) == original() {
        hide(cur, true);
    } else {
        delete(cur);
    }
    set(super::id::VISIBLE, np, true);
    "You're the nearest person now (Back to my character undoes it)".into()
}

/// Every frame (not a job): while the player is someone else, the story character is kept hidden under them
/// (so the game never parks it away), and brought back if the borrowed person dies.
pub(super) fn transform_frame(me: Thing) {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    static DEAD_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
    let Some(orig) = original() else { return };
    if BUSY.load(Ordering::Relaxed) {
        return;
    }
    if me == orig {
        // Control came back some other way (a cutscene, the game's own switch).
        hide(orig, false);
        set_original(None);
        return;
    }
    let now = Instant::now();
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    if next.is_none_or(|t| now >= t) && exists(orig) {
        *next = Some(now + Duration::from_secs(1));
        let at = position(me);
        let [p0, p1] = cells(v3(at.x, at.y, at.z - 25.0));
        call(id::SET_POSITION_EXACT, &with(orig, &[p0, p1, b(true), b(true), b(false), f(-1.0)]));
        if yes(call(id::IS_VISIBLE, &with(orig, &[]))) {
            hide(orig, true);
        }
    }
    drop(next);
    let mut dead = DEAD_SINCE.lock().unwrap_or_else(|e| e.into_inner());
    if yes(call(id::IS_DEAD, &with(me, &[]))) {
        let since = *dead.get_or_insert(now);
        if now.duration_since(since) > Duration::from_millis(2500) {
            *dead = None;
            JOBS.lock().unwrap_or_else(|e| e.into_inner()).push_back(Job::Restore);
        }
    } else {
        *dead = None;
    }
}

fn delete_made() -> String {
    let made: Vec<Thing> = std::mem::take(&mut *MADE.lock().unwrap_or_else(|e| e.into_inner()));
    let gone = made.into_iter().filter(|&p| delete(p)).count();
    net::tell_unspawn();
    format!("Removed {gone} people")
}

// ---------------------------------------------------------------------------------------------------------
// Weapons.

/// The weapon groups, as the game names them, and as the menu shows them.
const WEAPON_GROUPS: [(&str, &str); 11] = [
    ("GROUP_PISTOL", "Pistols"),
    ("GROUP_REVOLVER", "Revolvers"),
    ("GROUP_SMG", "SMGs"),
    ("GROUP_RIFLE", "Assault rifles"),
    ("GROUP_REPEATER", "Rifles"),
    ("GROUP_MG", "Machine guns"),
    ("GROUP_SHOTGUN", "Shotguns"),
    ("GROUP_SNIPER", "Sniper rifles"),
    ("GROUP_HEAVY", "Heavy and launchers"),
    ("GROUP_THROWN", "Throwables"),
    ("GROUP_MELEE", "Melee"),
];
/// Shown for a weapon in none of the groups above.
pub(crate) const OTHER_GROUP: &str = "Tools and other";

/// The weapons the game says are weapons: hash, name, group shown. Read once in the game.
static VALID: Mutex<Vec<(u32, &'static str, &'static str)>> = Mutex::new(Vec::new());
static VALIDATED: AtomicBool = AtomicBool::new(false);

/// Once in the game (not a job): which listed weapons are weapons here, and their groups.
pub(super) fn validate_weapons() {
    if VALIDATED.swap(true, Ordering::Relaxed) {
        return;
    }
    let groups: Vec<(u32, &str)> = WEAPON_GROUPS.iter().map(|(game, shown)| (super::joaat(game), *shown)).collect();
    let mut out = Vec::new();
    for &(hash, name) in weapons::WEAPONS.iter() {
        if !yes(call(id::IS_WEAPON, &[u64::from(hash)])) {
            continue;
        }
        let group = call(id::WEAPON_GROUP, &[u64::from(hash)])[0] as u32;
        let shown = groups.iter().find(|g| g.0 == group).map_or(OTHER_GROUP, |g| g.1);
        out.push((hash, name, shown));
    }
    log(&format!("weapons: {} of {} listed are weapons in this game", out.len(), weapons::WEAPONS.len()));
    *VALID.lock().unwrap_or_else(|e| e.into_inner()) = out;
}

/// The weapon groups that have weapons, in order, with how many.
pub(crate) fn weapon_groups() -> Vec<(&'static str, usize)> {
    let valid = VALID.lock().unwrap_or_else(|e| e.into_inner());
    WEAPON_GROUPS
        .iter()
        .map(|g| g.1)
        .chain([OTHER_GROUP])
        .map(|g| (g, valid.iter().filter(|w| w.2 == g).count()))
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// The weapons of a group, by name.
pub(crate) fn weapons_in(group: &str) -> Vec<(u32, &'static str)> {
    let valid = VALID.lock().unwrap_or_else(|e| e.into_inner());
    let mut out: Vec<(u32, &'static str)> = valid.iter().filter(|w| w.2 == group).map(|w| (w.0, w.1)).collect();
    out.sort_by_key(|w| w.1.to_ascii_lowercase());
    out
}

fn fill_ammo(p: Thing, weapon: u32) {
    let ammo = call(id::AMMO_TYPE, &with(p, &[u64::from(weapon)]))[0] as u32;
    if ammo == 0 {
        return;
    }
    let mut max: i32 = 0;
    call(id::MAX_AMMO, &with(p, &[&mut max as *mut i32 as u64, u64::from(weapon)]));
    if max <= 0 {
        max = 9999;
    }
    call(id::SET_AMMO, &with(p, &[u64::from(ammo), i(max), 0]));
}

fn has_weapon(p: Thing, weapon: u32) -> bool {
    yes(call(id::HAS_WEAPON, &with(p, &[u64::from(weapon), 0, b(false)])))
}

/// Gives `weapon` (Kerosene's way: the item give, then ammo, then in hand). Only from a job.
fn give(p: Thing, weapon: u32, hold: bool) -> bool {
    if !has_weapon(p, weapon) {
        if let Err(why) = give_item(p, weapon, 1) {
            log(&format!("give weapon {weapon:08X}: {why}"));
        }
        for _ in 0..20 {
            if has_weapon(p, weapon) {
                break;
            }
            wait_ms(50);
        }
    }
    let has = has_weapon(p, weapon);
    if has {
        fill_ammo(p, weapon);
        if hold {
            call(id::HOLD_WEAPON, &with(p, &[u64::from(weapon), b(true), 0, b(false), b(false), 0]));
        }
    }
    has
}

fn weapon_name(hash: u32) -> String {
    weapons::WEAPONS.iter().find(|w| w.0 == hash).map_or_else(|| format!("{hash:08X}"), |w| w.1.to_string())
}

// ---------------------------------------------------------------------------------------------------------
// Bodyguards (Kerosene's, simpler: they join the player's group, which follows and fights with them).

/// The guard kinds: shown name and their models (Kerosene's presets).
const GUARD_KINDS: [(&str, &[&str]); 10] = [
    ("Private security", &["s_m_x_aa_privatesecurityhighend_00", "s_m_x_aa_privatesecurityhigh_00"]),
    ("SWAT (armoured)", &["s_m_x_aa_armoredswat_00"]),
    ("SWAT (light)", &["s_m_x_aa_lightarmoredswat_00"]),
    ("Elite coast guard", &["s_m_x_aa_elitecoastguardheavy_00", "s_m_x_aa_elitecoastguardlight_00", "s_m_x_aa_elitecoastguard_00"]),
    ("Penthouse security", &["g_m_m_penthouse_security_00", "g_m_m_penthouse_security_01"]),
    ("Bouncers", &["s_m_m_aa_bouncerhigh_00", "s_m_x_aa_bouncerlow_00"]),
    ("Guardia", &["g_m_m_guardia_grd_00", "g_m_m_guardia_00", "g_f_m_guardia_00"]),
    ("Hitman", &["cs_the_hitman", "cs_hitman"]),
    ("Valentina's bodyguard", &["cs_valentinabodyguard"]),
    ("Female security", &["s_f_x_aa_privatesecurityhighend_00", "s_f_x_di_privatesecurity_00", "s_f_x_aa_securityguard_00"]),
];
/// The weapon sets guards are given (the game's cheat loadouts; they take on made people).
const GUARD_SETS: [(&str, &str); 4] = [
    ("Basic", "LOADOUT_CHEAT_BASIC_WEAPONS"),
    ("Gunslinger", "LOADOUT_CHEAT_GUNSLINGER_WEAPONS"),
    ("Heavy", "LOADOUT_CHEAT_HEAVY_WEAPONS"),
    ("Stealth", "LOADOUT_CHEAT_STEALTH_WEAPONS"),
];
const GUARD_HEALTH: [(&str, i32); 4] = [("Normal", 200), ("Tough (x2)", 400), ("Tank (x4)", 800), ("Invincible", 800)];
/// At most this many (one per place around the player, as Kerosene).
const GUARD_MAX: usize = 7;
const GUARD_SLOTS: [(f32, f32); GUARD_MAX] = [(-1.4, -1.2), (1.4, -1.2), (-2.4, -2.6), (2.4, -2.6), (0.0, -3.0), (-3.4, -0.2), (3.4, -0.2)];

static GUARD_KIND: AtomicU8 = AtomicU8::new(0);
static GUARD_SET: AtomicU8 = AtomicU8::new(2);
static GUARD_LIFE: AtomicU8 = AtomicU8::new(1);

/// The bodyguard settings: 0 kind, 1 weapons, 2 health.
pub(crate) fn guard_setting(which: u8) -> String {
    match which {
        0 => GUARD_KINDS[usize::from(GUARD_KIND.load(Ordering::Relaxed)) % GUARD_KINDS.len()].0,
        1 => GUARD_SETS[usize::from(GUARD_SET.load(Ordering::Relaxed)) % GUARD_SETS.len()].0,
        _ => GUARD_HEALTH[usize::from(GUARD_LIFE.load(Ordering::Relaxed)) % GUARD_HEALTH.len()].0,
    }
    .to_string()
}

/// The next option of a bodyguard setting; what it is now.
pub(crate) fn next_guard_setting(which: u8) -> String {
    let (cell, n) = match which {
        0 => (&GUARD_KIND, GUARD_KINDS.len()),
        1 => (&GUARD_SET, GUARD_SETS.len()),
        _ => (&GUARD_LIFE, GUARD_HEALTH.len()),
    };
    let now = (usize::from(cell.load(Ordering::Relaxed)) + 1) % n;
    cell.store(now as u8, Ordering::Relaxed);
    guard_setting(which)
}

/// The bodyguards alive.
pub(crate) fn guards() -> usize {
    GUARDS.lock().unwrap_or_else(|e| e.into_inner()).len()
}

fn hire(n: u8) -> String {
    let kind = GUARD_KINDS[usize::from(GUARD_KIND.load(Ordering::Relaxed)) % GUARD_KINDS.len()];
    let set_name = GUARD_SETS[usize::from(GUARD_SET.load(Ordering::Relaxed)) % GUARD_SETS.len()].1;
    let life = usize::from(GUARD_LIFE.load(Ordering::Relaxed)) % GUARD_HEALTH.len();
    {
        let mut g = GUARDS.lock().unwrap_or_else(|e| e.into_inner());
        g.retain(|&p| exists(p) && !yes(call(id::IS_DEAD, &with(p, &[]))));
    }
    let mut made = 0;
    let mut last_why = String::new();
    for _ in 0..n {
        let have = guards();
        if have >= GUARD_MAX {
            break;
        }
        // The kind's models in turn, skipping ones this game doesn't have.
        let Some(model) = (0..kind.1.len())
            .map(|k| super::model_key(kind.1[(have + k) % kind.1.len()]))
            .find(|&m| yes(call(id::IS_PERSON_MODEL, &[m])))
        else {
            return format!("This game doesn't have the {} models", kind.0);
        };
        load_model(model, 6000);
        let me = me();
        let (sx, sy) = GUARD_SLOTS[have];
        let at = offset(me, v3(sx, sy, 0.0));
        let result = make_person(model, at, heading(me));
        model_done(model);
        let p = match result {
            Ok(p) if exists(p) => p,
            Ok(_) => continue,
            Err(why) => {
                last_why = why;
                continue;
            }
        };
        call(id::KEEP, &with(p, &[b(true), b(true)]));
        // On the player's side, in the player's group (which follows the player and fights with them).
        let side = call(id::SIDE, &with(me, &[]))[0] as u32;
        call(id::SET_SIDE, &with(p, &[u64::from(side)]));
        let group = thing(call(id::GROUP_OF, &with(me, &[])));
        if is(group) {
            call(id::JOIN_GROUP, &[p[0], p[1], group[0], group[1]]);
            call(id::GROUP_TELEPORT, &[p[0], p[1], group[0], group[1], b(true)]);
        }
        call(id::ACCURACY, &with(p, &[i(100)]));
        let health = GUARD_HEALTH[life].1;
        call(id::SET_MAX_HEALTH, &with(p, &[i(health)]));
        call(super::id::SET_HEALTH, &with(p, &[i(health), 0, 0, b(false), b(false)]));
        if life == GUARD_HEALTH.len() - 1 {
            set(super::id::INVINCIBLE, p, true);
            set(super::id::CAN_BE_HURT, p, false);
        }
        call(id::WEAPON_SET, &with(p, &[u64::from(super::joaat(set_name)), u64::from(super::joaat("loadout"))]));
        // In the player's vehicle, when there's a free seat.
        let v = vehicle_of(me);
        if is(v)
            && let Some(seat) = (0..8).find(|&s| yes(call(id::SEAT_FREE, &with(v, &[i(s)]))))
        {
            call(id::INTO_VEHICLE, &[p[0], p[1], v[0], v[1], i(seat)]);
        }
        GUARDS.lock().unwrap_or_else(|e| e.into_inner()).push(p);
        made += 1;
    }
    match made {
        0 if guards() >= GUARD_MAX => format!("You have {GUARD_MAX} bodyguards already (the most)"),
        0 => format!("No bodyguard could be made: {last_why}"),
        _ => format!("{made} bodyguard{} ready ({} with you)", if made == 1 { "" } else { "s" }, guards()),
    }
}

fn dismiss() -> String {
    let all: Vec<Thing> = std::mem::take(&mut *GUARDS.lock().unwrap_or_else(|e| e.into_inner()));
    let gone = all.into_iter().filter(|&p| delete(p)).count();
    format!("Dismissed {gone} bodyguards")
}

// ---------------------------------------------------------------------------------------------------------
// Animations (the game's scenarios, Kerosene's way).

/// Who an animation is played on: 0 the player, 1 the nearest person.
static ANIM_ON: AtomicU8 = AtomicU8::new(0);

pub(crate) fn anim_target() -> &'static str {
    if ANIM_ON.load(Ordering::Relaxed) == 0 { "You" } else { "The nearest person" }
}

pub(crate) fn next_anim_target() -> &'static str {
    ANIM_ON.fetch_xor(1, Ordering::Relaxed);
    anim_target()
}

fn anim_person(me: Thing) -> Option<Thing> {
    if ANIM_ON.load(Ordering::Relaxed) == 0 { Some(me) } else { nearest_person(me, 25.0) }
}

fn animate(n: u16) -> String {
    let Some(&(scenario, _, name)) = anims::ANIMATIONS.get(usize::from(n)) else { return "Not in the list".into() };
    let Some(p) = anim_person(me()) else { return "No one near enough".into() };
    call(id::CLEAR_TASKS, &with(p, &[b(true), b(false)]));
    call(id::SCENARIO, &with(p, &[u64::from(scenario), i(-1), b(true), 0, f(-1.0), b(false)]));
    // OdysseyVI 1.1.3B55: the animation on the player, for the multiplayer room.
    if p == me() {
        MY_ANIM.store(n, Ordering::Relaxed);
    }
    format!("Playing: {name}")
}

fn stop_animation() -> String {
    let Some(p) = anim_person(me()) else { return "No one near enough".into() };
    call(id::CLEAR_TASKS, &with(p, &[b(true), b(false)]));
    if p == me() {
        MY_ANIM.store(net::proto::NO_ANIM, Ordering::Relaxed);
    }
    "Animation stopped".into()
}

/// OdysseyVI 1.1.3B55: the trainer animation the player was last set playing (cleared when they move off).
static MY_ANIM: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(u16::MAX);

/// The animation the player is playing, for the room: none once they've moved (the animation is over).
pub(crate) fn my_animation(moving: bool) -> u16 {
    if moving {
        MY_ANIM.store(net::proto::NO_ANIM, Ordering::Relaxed);
    }
    MY_ANIM.load(Ordering::Relaxed)
}

/// Starts animation `n` (a scenario of [`anims::ANIMATIONS`]) on `p`, or stops whatever's playing.
pub(crate) fn play_on(p: Thing, n: u16) {
    call(id::CLEAR_TASKS, &with(p, &[b(true), b(false)]));
    if let Some(&(scenario, _, _)) = anims::ANIMATIONS.get(usize::from(n)) {
        call(id::SCENARIO, &with(p, &[u64::from(scenario), i(-1), b(true), 0, f(-1.0), b(false)]));
    }
}

/// OdysseyVI 1.1.3B55: the player's living bodyguards.
pub(crate) fn guard_people() -> Vec<Thing> {
    GUARDS.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().filter(|&p| exists(p) && !yes(call(id::IS_DEAD, &with(p, &[])))).collect()
}

// ---------------------------------------------------------------------------------------------------------
// Far-away cars (OdysseyVI 1.1.3B45).

/// The distances the cars around the player are looked for at, and the directions (eight each).
const FAR_RINGS: [f32; 5] = [60.0, 120.0, 200.0, 300.0, 400.0];

/// The cars around the player found by asking for the closest car to points on rings around them: each
/// with how far it is.
fn cars_around(me: Thing) -> Vec<(Thing, f32)> {
    let here = position(me);
    let mut out: Vec<(Thing, f32)> = Vec::new();
    for r in FAR_RINGS {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let [p0, p1] = cells(v3(here.x + r * a.cos(), here.y + r * a.sin(), here.z));
            let v = thing(call(id::CLOSEST_VEHICLE, &[p0, p1, f(r * 0.45), 0, i(70)]));
            if !exists(v) || out.iter().any(|o| o.0 == v) {
                continue;
            }
            let at = position(v);
            let d = ((at.x - here.x).powi(2) + (at.y - here.y).powi(2) + (at.z - here.z).powi(2)).sqrt();
            out.push((v, d));
        }
    }
    out
}

/// Whether a car is one to leave alone: the player's, a bodyguard's ride, one a mission or script keeps,
/// one a player drives.
fn keep_car(v: Thing, mine: Thing) -> bool {
    if v == mine || yes(call(id::IS_MISSION_ENTITY, &with(v, &[]))) {
        return true;
    }
    let driver = thing(call(id::IN_SEAT, &with(v, &[i(-1)])));
    exists(driver) && (yes(call(id::IS_A_PLAYER, &with(driver, &[]))) || GUARDS.lock().unwrap_or_else(|e| e.into_inner()).contains(&driver))
}

fn find_far_cars() -> String {
    let me = me();
    let mine = vehicle_of(me);
    let cars = cars_around(me);
    let kept = cars.iter().filter(|c| keep_car(c.0, mine)).count();
    let mut bands = [0usize; 5];
    for (_, d) in &cars {
        let band = FAR_RINGS.iter().position(|r| *d <= *r + 50.0).unwrap_or(FAR_RINGS.len() - 1);
        bands[band] += 1;
    }
    let line = format!(
        "{} cars found ({kept} kept by a mission or you): within 110 m {}, 170 m {}, 250 m {}, 350 m {}, further {}",
        cars.len(),
        bands[0],
        bands[1],
        bands[2],
        bands[3],
        bands[4]
    );
    for (v, d) in &cars {
        log(&format!("far cars: {:.0} m, model {:#018x}", d, call(super::id::MODEL, &with(*v, &[]))[0]));
    }
    line
}

/// Every frame (not a job): with "Remove cars that appear far away" on, every second, the cars found beyond
/// 40 m that nothing needs are removed (with their drivers); with the launcher's No traffic on, every two
/// seconds the parked-car makers across the whole map are turned off too.
pub(super) fn far_cars_frame(me: Thing) {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    static MAKERS: Mutex<Option<Instant>> = Mutex::new(None);
    let now = Instant::now();
    if super::pop_off_traffic() {
        let mut next = MAKERS.lock().unwrap_or_else(|e| e.into_inner());
        if next.is_none_or(|t| now >= t) {
            *next = Some(now + Duration::from_secs(2));
            let [a0, a1] = cells(v3(-20_000.0, -20_000.0, -1_000.0));
            let [b0, b1] = cells(v3(20_000.0, 20_000.0, 3_000.0));
            call(id::CAR_MAKERS_IN_AREA, &[a0, a1, b0, b1, b(false), b(false)]);
        }
    }
    if !super::held(super::Held::ClearFarCars) || BUSY.load(Ordering::Relaxed) {
        return;
    }
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    if next.is_some_and(|t| now < t) {
        return;
    }
    *next = Some(now + Duration::from_secs(1));
    drop(next);
    let mine = vehicle_of(me);
    let mut removed = 0;
    for (v, d) in cars_around(me) {
        if d < 40.0 || keep_car(v, mine) {
            continue;
        }
        let driver = thing(call(id::IN_SEAT, &with(v, &[i(-1)])));
        if exists(driver) && !yes(call(id::IS_MISSION_ENTITY, &with(driver, &[]))) {
            delete(driver);
        }
        if delete(v) {
            removed += 1;
        }
    }
    if removed > 0 {
        log(&format!("far cars: removed {removed}"));
    }
}

// ---------------------------------------------------------------------------------------------------------
// Run speed (Kerosene's: the move rate is capped at 1.15 by the game; a small forward push does the rest).

/// Every frame with a run speed above normal.
pub(super) fn run_boost(p: Thing, mult: f32) {
    set_f(super::id::MOVE_RATE, p, mult.min(1.15));
    if mult <= 1.001 {
        return;
    }
    let ask = |id: u64| yes(call(id, &with(p, &[])));
    if !ask(id::ON_FOOT) || ask(id::IN_AIR) || ask(id::RAGDOLL) || ask(id::SWIMMING) || ask(id::CLIMBING) || ask(id::FALLING) {
        return;
    }
    let normal = if ask(id::SPRINTING) {
        7.0
    } else if ask(id::RUNNING) {
        4.5
    } else if ask(id::WALKING) {
        1.6
    } else {
        return;
    };
    let speed = float(call(super::id::SPEED, &with(p, &[])));
    let target = normal * mult;
    if !speed.is_finite() || speed < 0.8 || speed > target + 0.5 || speed > 12.0 {
        return;
    }
    let push = (0.6 * (target - speed) + 0.3).clamp(0.0, 1.5);
    let [a0, a1] = cells(v3(0.0, push, 0.0));
    let [o0, o1] = cells(v3(0.0, 0.0, 0.0));
    // (entity, type 1, force, offset, 0, relative, true, true, false, true), as Kerosene.
    call(id::PUSH, &with(p, &[i(1), a0, a1, o0, o1, 0, b(true), b(true), b(true), b(false), b(true)]));
}

// ---------------------------------------------------------------------------------------------------------

fn run(job: Job) -> String {
    match job {
        Job::Spawn(n) => spawn_person(n),
        Job::Become(n) => become_model(n),
        Job::Restore => restore(),
        Job::SwitchOther => switch_other(),
        Job::BecomeNearest => become_nearest(),
        Job::DeleteSpawned => delete_made(),
        Job::Give(w) => {
            if give(me(), w, true) { format!("{} given", weapon_name(w)) } else { format!("{}: the game didn't give it", weapon_name(w)) }
        }
        Job::GiveAll => {
            let all: Vec<u32> = VALID.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|w| w.0).collect();
            if all.is_empty() {
                return "The weapons aren't read yet: load into the game first".into();
            }
            let p = me();
            let n = all.iter().filter(|&&w| give(p, w, false)).count();
            format!("Gave {n} of {} weapons", all.len())
        }
        Job::Refill => {
            let p = me();
            let all: Vec<u32> = VALID.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|w| w.0).collect();
            for w in all {
                if has_weapon(p, w) {
                    fill_ammo(p, w);
                }
            }
            call(id::REFILL, &with(p, &[]));
            "Ammo filled".into()
        }
        Job::Hire(n) => hire(n),
        Job::Dismiss => dismiss(),
        Job::Animate(n) => animate(n),
        Job::StopAnimation => stop_animation(),
        Job::FindFarCars => find_far_cars(),
        Job::Avatar(n) => net::make_avatar(n),
        Job::AvatarVehicle(n) => net::make_avatar_vehicle(n),
        Job::AvatarWeapon(n) => net::arm_avatar(n),
        Job::RemoteSpawn => net::make_remote_spawn(),
        Job::WorldCopy => net::world::make_job(),
        Job::AvatarGuard(n) => net::sync::make_guard(n),
        Job::WardrobeRead => story::read_job(),
        Job::Wear(item, on) => story::wear_job(item, on),
        Job::TakeOffAll => story::take_off_all_job(),
        Job::SaveOutfit(n) => story::save_outfit_job(n),
        Job::WearOutfit(n) => story::wear_outfit_job(n),
        Job::StoryOutfit => story::story_outfit_job(),
    }
}

/// Every command number here is a known one (for the hook's check).
pub(super) fn all_ids() -> Vec<u64> {
    id::ALL.iter().chain(net::IDS.iter()).chain(net::sync::IDS.iter()).chain(net::world::IDS.iter()).chain(story::ids().iter()).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_names_read_as_words() {
        assert_eq!(pretty("s_m_y_cop_01"), "S M Y Cop 01");
        assert_eq!(pretty("cs_the_hitman"), "Cs The Hitman");
        assert_eq!(pretty(""), "");
    }

    #[test]
    fn bodyguard_settings_cycle_round() {
        for which in 0..3 {
            let first = guard_setting(which);
            let n = match which {
                0 => GUARD_KINDS.len(),
                1 => GUARD_SETS.len(),
                _ => GUARD_HEALTH.len(),
            };
            for _ in 0..n {
                next_guard_setting(which);
            }
            assert_eq!(guard_setting(which), first);
        }
    }

    #[test]
    fn people_weapons_and_animations_are_listed() {
        assert!(people::PEOPLE.len() > 2000);
        assert!(people::PEOPLE.iter().all(|p| people::CATEGORIES.contains(&p.2)));
        assert!(people::PEOPLE.iter().all(|p| super::super::model_key(p.1) == p.0));
        assert!(weapons::WEAPONS.len() > 200 && weapons::WEAPONS.iter().all(|w| w.0 != 0x5595_784F));
        assert!(anims::ANIMATIONS.iter().all(|a| usize::from(a.1) < anims::GROUPS.len()));
        assert_eq!(id::ALL.len(), 59);
        let mut ids = id::ALL.to_vec();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 59);
    }
}
