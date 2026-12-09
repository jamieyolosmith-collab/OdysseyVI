//! Odyssey trainer: hotkeys that ask the title's own cheat code to act, on the title's own thread.
//! Built only with the `trainer` feature (`Build-OdysseyNN.cmd trainer`), and used only with
//! `VICTORY_TRAINER=1`. Single player only; nothing here touches anything online.
//!
//! Ported from Leonida Continued (ProjectLeonida/mandy, GPL-3.0-or-later):
//! `d3d12/crates/leonida-loader/src/game_actions.rs` (the patterns and how the hook is placed) and
//! `d3d12/apps/leonida/src/game_actions.rs` (the hook, the deferred call and the actions), written for the
//! 1.0.2.1 executable. Their notes (`docs/mod-menu.md`, "Game actions") say it was built and unit-tested
//! but not yet tried in the running title; neither was this port.
//!
//! How it works: the title reads cheat input once a frame in one function, called from one place. That
//! call is turned into a call of [`frame_hook`], which calls the title's function and then, if a hotkey
//! asked for something, hands the title's own deferred-call queue (the one its typed cheats go through) a
//! function of ours. So every action runs where the title runs its own cheats, never on a thread of ours.
//!
//! Hotkeys (Ctrl held, while the game's window is in front):
//! - Ctrl+F5: health and armour (the title's cheat 2), Ctrl+F6: clear the wanted level,
//!   Ctrl+Shift+F6: never wanted on/off, Ctrl+F7: raise the wanted level by one,
//! - Ctrl+F8: spawn a vehicle (the title's nine vehicle cheats in turn; which vehicle each is, is not known),
//! - Ctrl+F9: next weather, Ctrl+Shift+F9: let the weather run again,
//! - Ctrl+F12: one hour later, Ctrl+Shift+F12: stop or start the clock,
//! - Ctrl+F10: a numbered marker for the script-command recorder (1.1.3B39; the launcher turns it on),
//! - Num *: the in-game menu (see below).
//!
//! What is done is written to `%TEMP%\odyssey-trainer\log.txt`.
//!
//! OdysseyVI 1.1.3B22, the script hook: the title's script commands ("natives") are found by their own
//! code: each one, called with a negative argument count, writes its 64-bit hash where its first argument
//! would be (`cmp dword [rcx+0x10], 0 ; js` ... `mov rcx, imm64 ; mov [rax], rcx`): 6,867 in the 1.0.2.1
//! executable. All of them are written to `natives.txt` beside the log (hash and offset in the image).
//! Ctrl+F11 runs the calls in `call.txt` there, one a line, on the title's thread like the cheats:
//! `0x<hash> [args...]`, an argument a whole number, a number with a point (a float) or text in quotes;
//! what each returned goes to the log as hex, whole number and float. The call context is the title's:
//! arguments at +0, the result at +8, their count at +0x10 (a 32-bit number). Names are not known: the
//! hashes are not GTA V's, nor a plain hash of the names.
//!
//! OdysseyVI 1.1.3B29: the menu opens with Num * (it was Ctrl+F2), and has a money finder (see its section).
//!
//! OdysseyVI 1.1.3B31: once the money finder has set the cash, the trainer learns where the cash is kept
//! (pointer paths from the executable's data, `trainer-cash.txt`), so from then on "Set my cash" is one step.
//!
//! OdysseyVI 1.1.3B25, the in-game menu: Ctrl+F2 opens it ([`victory_core::menu`], drawn by the overlay's
//! window), the numpad works it (8 and 2 up and down, 5 or 6 to pick, 4 or 0 back; Num Lock on), and the
//! numpad reaches only the menu while it is up. God mode is the health cheat again every second. A vehicle
//! is spawned once its model has loaded: the title's vehicle cheat makes nothing while the model isn't in
//! memory, which it never was for one pressed once (a tester's nine presses, nine "run", no vehicle). Its
//! model, streaming request and "loaded?" come from the cheat's own code: `mov rcx, <model> ; call spawn`,
//! and in the spawner the calls at +0x22 (model to index), +0x81 (request) and +0x89 (loaded?).
#![cfg(all(windows, feature = "trainer"))]

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

// OdysseyVI 1.1.3B43: features run inside the game's scripts, and every vehicle's name built in.
#[path = "trainer_script.rs"]
mod script;
#[path = "trainer_vehicles.rs"]
mod vehicles;
// OdysseyVI 1.1.3B44: people, weapons and animations, built in (from Kerosene's lists).
#[path = "trainer_graphics.rs"]
mod graphics;
#[path = "trainer_people.rs"]
mod people;
#[path = "trainer_weapons.rs"]
mod weapons;
#[path = "trainer_anims.rs"]
mod anims;
// OdysseyVI 1.1.3B53: named places (gtadb's landmarks, through Kerosene), and the wardrobe's catalog (Kerosene's).
#[path = "trainer_locations.rs"]
mod locations;
#[path = "trainer_wardrobe.rs"]
mod wardrobe;

/// The switch that turns the trainer on (`=1`).
pub const ENV: &str = "VICTORY_TRAINER";

/// Whether this run asks for the trainer.
pub fn wanted() -> bool {
    std::env::var_os(ENV).is_some_and(|v| v == "1")
}

// ---------------------------------------------------------------------------------------------------------
// Where things are (Leonida's patterns).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Site {
    HookCall,
    CheatsUpdate,
    Defer,
    CheatDispatch,
    CheatTable,
    PlayerPed,
    WantedSet,
    WantedGet,
    WantedLevelAt,
    ClockSet,
    ClockTime,
    ClockPaused,
    WeatherClear,
    Density,
    DensityGet,
    TrafficGet,
    PeopleGet,
    SpawnFromDescription,
    VehicleSetup,
    SpawnQueued,
    VehicleMaker,
    CheatSpawnReturn,
    VehicleMaker2,
    FarCar,
    ModelInfoOf,
    PopFrame,
    TrafficFrame,
    OtherFrame,
    PopFlags,
}

const SITES: usize = Site::PopFlags as usize + 1;

/// The queue the title's own cheats are deferred to.
const CHEAT_QUEUE: u32 = 4;
/// The cheat table's entries.
const CHEATS: u32 = 16;
const CHEAT_HEALTH: u32 = 2;
const CHEAT_WEATHER: u32 = 6;
const CHEAT_VEHICLES: u32 = 7;
const VEHICLE_CHEATS: u32 = 9;
/// Where an entity keeps its id.
const ENTITY_ID_AT: usize = 0x9c;
/// Where an entity keeps its position (its matrix's fourth row; the title's "player position" function
/// reads it there).
const PED_POSITION_AT: usize = 0x70;

#[derive(Clone, Copy, Debug)]
enum Take {
    At(usize),
    Back(usize),
    Rel { at: usize, next: usize },
    Number(usize),
}

struct Place {
    what: &'static str,
    pattern: &'static str,
    takes: &'static [(Site, Take)],
}

const PLACES: &[Place] = &[
    Place {
        what: "the update step that reads the cheat buttons",
        pattern: "48 83 EC 28 E8 07 00 00 00 B0 01 48 83 C4 28 C3 56 57 53 48 83 EC 30 8B 35",
        takes: &[(Site::HookCall, Take::At(4)), (Site::CheatsUpdate, Take::At(16))],
    },
    Place {
        what: "the deferred call of a typed cheat",
        pattern: "B9 04 00 00 00 4C 8D 0D ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 01 48 89 02 4C 89 42 08 4C 8D 05 ?? ?? ?? ?? \
                  4C 89 4A 10 C7 00 00 00 00 00 4C 89 42 18 E8 ?? ?? ?? ??",
        takes: &[(Site::Defer, Take::Rel { at: 48, next: 52 })],
    },
    Place {
        what: "the cheat dispatcher",
        pattern: "8B 01 48 8D 48 F0 48 83 F9 03 73 0C 48 8D 0D ?? ?? ?? ?? 80 34 08 01 C3 48 8D 0D ?? ?? ?? ?? 48 FF 24 C1",
        takes: &[(Site::CheatDispatch, Take::At(0)), (Site::CheatTable, Take::Rel { at: 27, next: 31 })],
    },
    Place {
        what: "the function that gives the player's position",
        pattern: "48 83 EC 38 48 8B 05 ?? ?? ?? ?? 48 89 CA 48 85 C0 74 1B C5 F8 28 40 70",
        takes: &[(Site::PlayerPed, Take::Rel { at: 7, next: 11 })],
    },
    Place {
        what: "the function that sets a ped's wanted level",
        pattern: "8B 9E 9C 00 00 00 40 8A AC 24 ?? ?? ?? ?? 89 D7 45 89 C7 45 89 CD 89 D9 E8 ?? ?? ?? ?? 48 85 C0 \
                  0F 84 ?? ?? ?? ?? 44 8B A0 ?? ?? 00 00",
        takes: &[
            (Site::WantedSet, Take::Back(39)),
            (Site::WantedGet, Take::Rel { at: 25, next: 29 }),
            (Site::WantedLevelAt, Take::Number(41)),
        ],
    },
    Place {
        what: "the function that sets the time of day",
        pattern: "56 57 53 48 83 EC 50 C5 FC 10 05 ?? ?? ?? ?? 45 89 C1 41 89 D0 89 CA 48 8D 74 24 30 48 8D 0D ?? ?? ?? ?? 48 8D 3D",
        takes: &[(Site::ClockSet, Take::At(0)), (Site::ClockTime, Take::Rel { at: 31, next: 35 })],
    },
    Place {
        what: "the function that gives the length of a game minute",
        pattern: "80 3D ?? ?? ?? ?? 00 8B 05 ?? ?? ?? ?? 75 ?? C5 FA 10 05 ?? ?? ?? ?? C5 F0 57 C9 31 C9 C5 FA 59",
        takes: &[(Site::ClockPaused, Take::Rel { at: 2, next: 7 })],
    },
    Place {
        what: "the function that lets the weather run again",
        pattern: "48 83 EC 28 C5 F0 57 C9 B9 FF FF FF FF 41 B0 01 C7 05 ?? ?? ?? ?? FF FF FF FF E8",
        takes: &[(Site::WeatherClear, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B28: (group, value) -> the group's spawn density for this frame, 0 to 1, in an
        // array the title puts back to 1 every frame; its population scripts' density commands call it.
        what: "the function that sets a spawn group's density for this frame",
        pattern: "C5 FA 10 05 ?? ?? ?? ?? C5 E8 57 D2 89 C8 48 8D 0D ?? ?? ?? ?? C5 FA 5D C1 C5 F2 C2 CA 01 C5 F0 55 C0 C5 FA 11 44 81 08 C3",
        takes: &[(Site::Density, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B30: group -> its density this frame (1 for a group past the array); what the
        // population code reads, and 0 there means "spawn none".
        what: "the function that gives a spawn group's density",
        pattern: "83 F9 06 7F 10 89 C8 48 8D 15 ?? ?? ?? ?? C5 FA 10 44 82 08 C3",
        takes: &[(Site::DensityGet, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B33: the vehicle population's wanted count: the count from the zone, times the
        // traffic density (a call to a jump to `density * zone's density`), at most the most there may be.
        what: "the traffic density the vehicle count is worked out from",
        pattern: "41 29 D0 C4 C1 62 2A F0 E8 ?? ?? ?? ?? C4 E2 79 18 15",
        takes: &[(Site::TrafficGet, Take::Rel { at: 9, next: 13 })],
    },
    Place {
        // OdysseyVI 1.1.3B33: the same for people: a count from the population, times the people density.
        what: "the people density the people count is worked out from",
        pattern: "FF 50 48 89 C7 89 46 08 E8 ?? ?? ?? ?? C5 F2 2A CF",
        takes: &[(Site::PeopleGet, Take::Rel { at: 9, next: 13 })],
    },
    Place {
        // OdysseyVI 1.1.3B34: (description, callbacks) -> the new vehicle's id, or -1: makes a vehicle from a
        // description (model at +0xbc, position at +0xa0, heading at +0xb0); both its callers (population
        // code, not scripts) take -1 as "none made".
        what: "the function that makes a vehicle from a description",
        pattern: "41 57 41 56 41 55 41 54 56 57 55 53 48 81 EC 88 0C 00 00 C5 78 29 8C 24",
        takes: &[(Site::SpawnFromDescription, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B34: the setup of a vehicle's creation settings, done by every way a vehicle is made
        // (36 callers, the cheat's spawner among them): counted, to see which ones make the traffic.
        what: "the setup of a new vehicle's settings",
        pattern: "56 57 53 48 83 EC 30 C5 F8 29 74 24 20 31 C0 C5 F8 57 C0 48",
        takes: &[(Site::VehicleSetup, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B34: a population function that makes vehicles through the queued maker: counted.
        what: "a population function that makes vehicles through the queue",
        pattern: "41 57 41 56 41 55 41 54 56 57 55 53 48 81 EC 28 09 00 00 F6",
        takes: &[(Site::SpawnQueued, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B35: the vehicle cheat spawner's call of the title's vehicle maker (closures, closures,
        // settings, closures) -> the new vehicle's id, or -1; every caller takes -1 as "none made". B34's census
        // showed traffic made through it (its settings are set up inside it). Also where the cheat's call returns.
        what: "the title's vehicle maker, from the cheat spawner's call",
        pattern: "48 89 41 18 C4 C1 7C 11 01 C5 F8 77 E8 ?? ?? ?? ?? 48 C7 86 50 03 00 00 16 00 00 00",
        takes: &[(Site::VehicleMaker, Take::Rel { at: 13, next: 17 }), (Site::CheatSpawnReturn, Take::At(17))],
    },
    Place {
        // OdysseyVI 1.1.3B36: the title's other vehicle maker (description, settings) -> id, or -1 ("none
        // made", which it answers itself when its check fails): B35's run showed traffic still made
        // through it (its settings set up in its callee) with the first maker stopped.
        what: "the title's other vehicle maker",
        pattern: "56 57 48 83 EC 28 48 89 CF 0F B7 09 48 89 D6 48 8B 57 08 E8 ?? ?? ?? ?? 84 C0 74 12 48 8B 4F 08 48 89 F2 48 83 C4 28 5F 5E E9 12 00 00 00",
        takes: &[(Site::VehicleMaker2, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B38: (placement, ...) -> nothing: makes a far-away car (a light stand-in entity,
        // drawn at low detail, in a pool of its own, moving along the roads; it's turned into a real car as
        // you near it) from the world's placement of a moving vehicle. It already returns without making
        // one when its checks say so; with No traffic on it returns at once, so none are made at all.
        what: "the maker of far-away (stand-in) cars",
        pattern: "41 57 41 56 41 55 41 54 56 57 55 53 48 81 EC E8 01 00 00 C5 F8 29 B4 24 D0 01 00 00 48 89 D3 48 8D 54 24 50 48 89 CE E8 ?? ?? ?? ?? 48 8D 7C 24 40 48 89 F1 48 89 FA E8",
        takes: &[(Site::FarCar, Take::At(0))],
    },
    Place {
        // OdysseyVI 1.1.3B39: entity -> its model's hash: the entity's model record (+0x20), its index
        // there (+0x5c), the registry's index -> model info function (called here), the hash at +0x60.
        what: "the registry's index-to-model-info function",
        pattern: "48 8B 40 20 48 85 C0 74 ?? 8B 48 5C E8 ?? ?? ?? ?? 48 85 C0 74 ?? 48 8B 40 60",
        takes: &[(Site::ModelInfoOf, Take::Rel { at: 13, next: 17 })],
    },
    Place {
        // OdysseyVI 1.1.3B39: three of the population scripts' "this frame" multipliers, side by side:
        // set (people), the lowest asked (traffic) and the lowest asked (another group). The title puts
        // them back every frame.
        what: "the population's this-frame multipliers",
        pattern: "C5 FA 11 05 ?? ?? ?? ?? C3 CC CC CC CC CC CC CC C5 FA 10 0D ?? ?? ?? ?? C5 F2 5D C0 C5 FA 11 05 ?? ?? ?? ?? C3 CC CC CC CC CC CC CC CC CC CC CC C5 FA 10 0D ?? ?? ?? ?? C5 F2 5D C0 C5 FA 11 05",
        takes: &[
            (Site::PopFrame, Take::Rel { at: 4, next: 8 }),
            (Site::TrafficFrame, Take::Rel { at: 0x20, next: 0x24 }),
            (Site::OtherFrame, Take::Rel { at: 0x40, next: 0x44 }),
        ],
    },
    Place {
        // OdysseyVI 1.1.3B39: where the title puts the population's switches back (four bytes of 1, after
        // a multiplier of 1.0).
        what: "the population's switches",
        pattern: "C7 05 ?? ?? ?? ?? 00 00 80 3F C7 05 ?? ?? ?? ?? 01 01 01 01",
        takes: &[(Site::PopFlags, Take::Rel { at: 12, next: 20 })],
    },
];

// ---------------------------------------------------------------------------------------------------------
// OdysseyVI 1.1.3B34, the vehicle census: the title's ways of making vehicles, each counted by where it was
// called from (logged every 10 s while it changes), so a run shows which one makes the traffic. The maker
// from a description ([`Site::SpawnFromDescription`]) is also stopped (it returns -1, "none made") while
// No traffic is on.

/// What each counted function is, for the log ([`census_note`]'s `id`).
const CENSUS_NAMES: [&str; 6] = ["vehicle from a description", "vehicle settings", "queued vehicle", "vehicle maker", "other vehicle maker", "far-away car"];
/// OdysseyVI 1.1.3B35: where the cheat spawner's call of the maker returns (never stopped: the trainer's own).
static CHEAT_SPAWN_RETURN: AtomicU64 = AtomicU64::new(0);
/// Models seen made (indices in the title's model registry), each once.
static SEEN_INDICES: [AtomicU32; 64] = [const { AtomicU32::new(0) }; 64];
/// Call sites seen: `id << 48 | caller's offset in the image`, and how many calls.
static CENSUS: [(AtomicU64, AtomicU64); 64] = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; 64];
/// Calls stopped because No traffic is on.
static CENSUS_STOPPED: AtomicU64 = AtomicU64::new(0);
/// OdysseyVI 1.1.3B62: how many vehicles the trainer is making itself now (other players' and the shared
/// world's): while any are, No traffic lets the vehicle makers run, or the game never finishes making them
/// (every one of them timed out before, so others' vehicles never showed with No traffic on).
pub(crate) static OURS_MAKING: AtomicU32 = AtomicU32::new(0);
static IMAGE_BASE: AtomicU64 = AtomicU64::new(0);

/// Called by a census stub on entry to a counted function: counts the call site, and says whether to
/// stop the call (return -1 at once).
extern "win64" fn census_note(ret: usize, id: u32, third: usize, first: usize) -> bool {
    let base = IMAGE_BASE.load(Ordering::Relaxed) as usize;
    let key = (u64::from(id) << 48) | (ret.wrapping_sub(base) as u64 & 0xFFFF_FFFF_FFFF);
    for (k, n) in &CENSUS {
        let mut now = k.load(Ordering::Relaxed);
        if now == 0 {
            // Claim the empty place, or see who did.
            now = match k.compare_exchange(0, key, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => key,
                Err(v) => v,
            };
        }
        if now == key {
            n.fetch_add(1, Ordering::Relaxed);
            break;
        }
    }
    // The maker's settings (its third argument) hold the model's index at +0x630: noted once each (not
    // while No traffic stops it: then it's called over and over, and nothing is made).
    let traffic_off = POP_OFF.load(Ordering::Relaxed) & POP_TRAFFIC != 0;
    if id == 3 && !traffic_off && third != 0 && let Some(index) = read_u32(third + 0x630) {
        let index = index & 0x3F_FFFF;
        if index != 0 && index != 0x3F_FFFF {
            for slot in &SEEN_INDICES {
                match slot.compare_exchange(0, index, Ordering::Relaxed, Ordering::Relaxed) {
                    Ok(_) => break,
                    Err(v) if v == index => break,
                    Err(_) => {}
                }
            }
        }
    }
    let ours = ret as u64 == CHEAT_SPAWN_RETURN.load(Ordering::Relaxed) || OURS_MAKING.load(Ordering::Relaxed) > 0;
    let stop = traffic_off && !ours && (id == 0 || id == 3 || id == 4 || id == 5);
    if stop {
        CENSUS_STOPPED.fetch_add(1, Ordering::Relaxed);
    }
    stop
}

/// The census stub for a function whose first `prologue` bytes (whole, position-independent instructions)
/// are given, at `stub`: saves the four argument registers, calls [`census_note`] with the return address
/// and `id`, puts them back, then returns -1 if told to, else runs the prologue and jumps to `back`.
fn census_stub(prologue: &[u8], id: u32, back: usize) -> Vec<u8> {
    let mut c = vec![
        0x51, // push rcx
        0x52, // push rdx
        0x41, 0x50, // push r8
        0x41, 0x51, // push r9
        0x48, 0x8B, 0x4C, 0x24, 0x20, // mov rcx, [rsp+0x20] (the return address)
        0x4C, 0x8B, 0x44, 0x24, 0x08, // mov r8, [rsp+8] (the third argument, as saved)
        0x4C, 0x8B, 0x4C, 0x24, 0x18, // mov r9, [rsp+0x18] (the first argument, as saved)
        0xBA, // mov edx, id
    ];
    c.extend(id.to_le_bytes());
    c.extend([0x48, 0x83, 0xEC, 0x28]); // sub rsp, 0x28 (home space; the stack 16-aligned at the call)
    c.extend([0x48, 0xB8]); // mov rax, census_note
    c.extend((census_note as extern "win64" fn(usize, u32, usize, usize) -> bool as usize as u64).to_le_bytes());
    c.extend([
        0xFF, 0xD0, // call rax
        0x48, 0x83, 0xC4, 0x28, // add rsp, 0x28
        0x41, 0x59, // pop r9
        0x41, 0x58, // pop r8
        0x5A, // pop rdx
        0x59, // pop rcx
        0x84, 0xC0, // test al, al
        0x74, 0x06, // je over the next two
        0xB8, 0xFF, 0xFF, 0xFF, 0xFF, // mov eax, -1
        0xC3, // ret
    ]);
    c.extend(prologue);
    c.extend([0xFF, 0x25, 0, 0, 0, 0]); // jmp [rip+0]
    c.extend((back as u64).to_le_bytes());
    c
}

/// OdysseyVI 1.1.3B36: points the spawner's `vaddss xmm1, xmm1, [rip+2.0]` (the height above the player)
/// at a 0.0 of ours within reach. Gives the instruction's address.
///
/// # Safety
/// Once, at install, before anything spawns.
unsafe fn lower_spawns() -> Result<usize, String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let game = GAME.get().ok_or("no game")?;
    let (spawn, ..) = game.spawner().ok_or("the spawner wasn't found")?;
    let at = spawn + 0xD0;
    let mut code = [0u8; 8];
    if !read_bytes(at, &mut code) || code[..4] != [0xC5, 0xF2, 0x58, 0x0D] {
        return Err("its code isn't what was expected".into());
    }
    let from = (at + 8).wrapping_add_signed(i32::from_le_bytes(code[4..8].try_into().map_err(|_| "disp")?) as isize);
    if read_u32(from) != Some(2.0f32.to_bits()) {
        return Err("the height isn't 2 m".into());
    }
    let zero = crate::code_stubs::near(at).ok_or("no memory near it")?;
    let disp = i32::try_from(zero as i64 - (at + 8) as i64).map_err(|_| "out of reach")?;
    // SAFETY: fresh memory of ours (zeroed: the 0.0); then the instruction's 4-byte displacement.
    unsafe {
        (zero as *mut f32).write(0.0);
        let mut old = 0;
        if VirtualProtect((at + 4) as *const _, 4, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("Windows wouldn't make it writable".into());
        }
        std::ptr::copy_nonoverlapping(disp.to_le_bytes().as_ptr(), (at + 4) as *mut u8, 4);
        VirtualProtect((at + 4) as *const _, 4, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, 8);
    }
    Ok(at)
}

/// Routes a counted function through its census stub: its first `prologue` bytes must be `expect`.
///
/// # Safety
/// The site is the start of the function, inside the image's code; nothing runs it yet.
unsafe fn census_hook(site: Site, expect: &[u8], id: u32) -> Result<usize, String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let game = GAME.get().ok_or("no game")?;
    let at = game.at(site).ok_or("not found")?;
    let mut code = vec![0u8; expect.len()];
    if expect.len() < 5 || !read_bytes(at, &mut code) || code != expect {
        return Err("its code isn't what was expected".into());
    }
    let stub_code = census_stub(expect, id, at + expect.len());
    let stub = crate::code_stubs::near(at).ok_or("no memory near it")?;
    let jump = crate::code_stubs::jump(at, stub).ok_or("out of reach")?;
    let mut patch = vec![0x90u8; expect.len()];
    patch[..5].copy_from_slice(&jump);
    // SAFETY: fresh writable memory of ours; then the function's first whole instructions, made writable.
    unsafe {
        std::ptr::copy_nonoverlapping(stub_code.as_ptr(), stub as *mut u8, stub_code.len());
        FlushInstructionCache(GetCurrentProcess(), stub as *const _, stub_code.len());
        let mut old = 0;
        if VirtualProtect(at as *const _, patch.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("Windows wouldn't make it writable".into());
        }
        std::ptr::copy_nonoverlapping(patch.as_ptr(), at as *mut u8, patch.len());
        VirtualProtect(at as *const _, patch.len(), old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, patch.len());
    }
    Ok(at)
}

/// OdysseyVI 1.1.3B35: the model registry's hash for `index`. 1.1.3B39: read straight from the model's
/// info (the hash at +0x60, the way the title's own "entity's model" command does), else as before: the
/// title's model-to-index lookup read backwards.
fn model_hash(index: u32) -> Option<u64> {
    if let Some(info) = model_info(index)
        && let Some(hash) = read_u64(info + MODEL_HASH_AT)
        && hash != 0
    {
        return Some(hash);
    }
    registry()?.into_iter().find(|&(_, i)| i == index & 0x3F_FFFF).map(|(h, _)| h)
}

/// Where a model's info keeps its 64-bit hash, its kind (low 3 bits; 5 is a vehicle) and, for a vehicle,
/// its type number and two numbers that may be its group (1.1.3B39's snapshot is to tell).
const MODEL_HASH_AT: usize = 0x60;
const MODEL_KIND_AT: usize = 0x99;
const MODEL_KIND_VEHICLE: u8 = 5;
const VEHICLE_TYPE_AT: usize = 0x1DC;
const VEHICLE_GROUP_A_AT: usize = 0x3DA;
const VEHICLE_GROUP_B_AT: usize = 0x118;

/// OdysseyVI 1.1.3B39: every (hash, index) in the title's model registry: its model-to-index lookup's
/// table (buckets of 64-bit hashes and their indices), found from the lookup's own code.
fn registry() -> Option<Vec<(u64, u32)>> {
    let game = GAME.get()?;
    let (_, index_of, ..) = game.spawner()?;
    let mut code = [0u8; 0x28];
    // mov r10d, [rip+count] at +9 ; lea r10, [rip+table] at +0x20
    if !read_bytes(index_of, &mut code) || code[9..12] != [0x44, 0x8B, 0x15] || code[0x20..0x23] != [0x4C, 0x8D, 0x15] {
        return None;
    }
    let rel = |at: usize| i32::from_le_bytes(code[at + 3..at + 7].try_into().unwrap_or_default()) as isize;
    let count_at = (index_of + 9 + 7).wrapping_add_signed(rel(9));
    let table = (index_of + 0x20 + 7).wrapping_add_signed(rel(0x20));
    let buckets = read_u32(count_at)? as usize;
    let mut out = Vec::new();
    for b in 0..buckets.min(1 << 16) {
        let bucket = table + 8 + b * 0x58;
        let Some(n) = read_u32(bucket + 4).map(|n| n as usize) else { continue };
        if n == 0 || n > 1 << 16 {
            continue;
        }
        let (Some(keys), Some(values)) = (read_u64(bucket + 8), read_u64(bucket + 0x18)) else { continue };
        let (mut k, mut v) = (vec![0u8; n * 8], vec![0u8; n * 4]);
        if !read_bytes(keys as usize, &mut k) || !read_bytes(values as usize, &mut v) {
            continue;
        }
        for (key, value) in k.chunks_exact(8).zip(v.chunks_exact(4)) {
            let hash = u64::from_le_bytes(key.try_into().unwrap_or_default());
            let index = u32::from_le_bytes(value.try_into().unwrap_or_default()) & 0x3F_FFFF;
            if hash != 0 && index != 0x3F_FFFF {
                out.push((hash, index));
            }
        }
    }
    Some(out)
}

/// OdysseyVI 1.1.3B39: a model's info for its registry index, as the title's own function finds it
/// ([`Site::ModelInfoOf`]): a bit saying the index is in use, then an array of pointers, `index * stride`
/// in. Read through the system, so a moved or missing table gives nothing instead of a crash.
fn model_info(index: u32) -> Option<usize> {
    static TABLE: OnceLock<Option<(usize, usize, usize)>> = OnceLock::new();
    fn find() -> Option<(usize, usize, usize)> {
        let f = GAME.get()?.at(Site::ModelInfoOf)?;
        let mut c = [0u8; 0x48];
        if !read_bytes(f, &mut c)
            || c[..6] != [0x81, 0xE1, 0xFF, 0xFF, 0x3F, 0x00]
            || c[0x0E..0x11] != [0x48, 0x8B, 0x05]
            || c[0x26..0x29] != [0x48, 0x8B, 0x05]
            || c[0x3D..0x40] != [0x0F, 0xAF, 0x0D]
        {
            return None;
        }
        let rel = |at: usize, next: usize| -> Option<usize> {
            Some((f + next).wrapping_add_signed(i32::from_le_bytes(c.get(at..at + 4)?.try_into().ok()?) as isize))
        };
        Some((rel(0x11, 0x15)?, rel(0x29, 0x2D)?, rel(0x40, 0x44)?))
    }
    let (bits_at, array_at, stride_at) = (*TABLE.get_or_init(find))?;
    let index = index & 0x3F_FFFF;
    if index == 0x3F_FFFF {
        return None;
    }
    let bits = read_u64(bits_at)? as usize;
    let mut byte = [0u8; 1];
    if bits == 0 || !read_bytes(bits + (index >> 3) as usize, &mut byte) || (byte[0] >> (index & 7)) & 1 == 0 {
        return None;
    }
    let array = read_u64(array_at)? as usize;
    let stride = read_u32(stride_at)?;
    if array == 0 || stride == 0 {
        return None;
    }
    let info = read_u64(array + index.wrapping_mul(stride) as usize)? as usize;
    (info > 0x10000).then_some(info)
}

fn read_u8(address: usize) -> Option<u8> {
    let mut b = [0u8; 1];
    read_bytes(address, &mut b).then_some(b[0])
}

/// OdysseyVI 1.1.3B39: one vehicle model of the game, from its info.
#[derive(Clone, Copy, Debug)]
struct VehicleModel {
    hash: u64,
    index: u32,
    info: usize,
    /// The number the title's "is this model a ..." checks look at (car, bike, boat... not known which).
    kind: u32,
    /// Two numbers that may be the vehicle's group (muscle, sports...): the snapshot is to tell.
    group_a: u8,
    group_b: u32,
}

/// OdysseyVI 1.1.3B39: every vehicle model the game has (its model registry, the vehicle kind in each
/// model's info), sorted by type number then name; looked up once, again while the game isn't ready.
fn all_vehicles() -> Vec<VehicleModel> {
    static ALL: Mutex<Vec<VehicleModel>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if all.is_empty()
        && let Some(entries) = registry()
    {
        let mut out: Vec<VehicleModel> = entries
            .into_iter()
            .filter_map(|(hash, index)| {
                let info = model_info(index)?;
                (read_u8(info + MODEL_KIND_AT)? & 7 == MODEL_KIND_VEHICLE).then_some(())?;
                Some(VehicleModel {
                    hash,
                    index,
                    info,
                    kind: read_u32(info + VEHICLE_TYPE_AT)?,
                    group_a: read_u8(info + VEHICLE_GROUP_A_AT)? & 0x1F,
                    group_b: read_u32(info + VEHICLE_GROUP_B_AT)?,
                })
            })
            .collect();
        out.sort_by_cached_key(|v| (v.kind, vehicle_name(v.hash), v.hash));
        out.dedup_by_key(|v| v.hash);
        *all = out;
    }
    all.clone()
}

/// OdysseyVI 1.1.3B40: what a vehicle type number is, as found in the game by spawning each (B39's list).
fn vehicle_kind_name(kind: u32) -> Option<&'static str> {
    Some(match kind {
        1 => "Planes",
        2 => "Quad bikes",
        5 => "Helicopters",
        7 => "Motorcycles",
        8 => "Bicycles",
        9 => "Boats",
        10 => "Kayaks",
        12 => "Train cars",
        13 => "Trains",
        _ => return None,
    })
}

fn vehicle_kind_label(kind: u32) -> String {
    vehicle_kind_name(kind).map_or_else(|| format!("Type {kind}"), str::to_string)
}

/// The vehicle type numbers there are, and how many of each.
fn vehicle_kinds() -> Vec<(u32, usize)> {
    let mut out: Vec<(u32, usize)> = Vec::new();
    for v in all_vehicles() {
        match out.iter_mut().find(|(k, _)| *k == v.kind) {
            Some((_, n)) => *n += 1,
            None => out.push((v.kind, 1)),
        }
    }
    out.sort_unstable();
    out
}

/// Text written in place in a model's info: runs of 4+ letters, digits or `_ - .` ending in a zero.
fn inline_text(bytes: &[u8]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, &b) in bytes.iter().enumerate() {
        let word = b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.';
        match (word, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if b == 0 && i - s >= 4 {
                    out.push((s, String::from_utf8_lossy(&bytes[s..i]).into_owned()));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// OdysseyVI 1.1.3B39: writes `model-snapshot.txt`: every vehicle model with its numbers, any names
/// written in its info, and the first few infos in full, so what the numbers are can be worked out.
fn model_snapshot() -> Result<String, String> {
    use std::fmt::Write as _;
    let all = all_vehicles();
    if all.is_empty() {
        return Err("the game's model list isn't readable yet (load into the game first)".into());
    }
    const DUMP: usize = 0x600;
    let mut t = String::new();
    let _ = writeln!(t, "# OdysseyVI trainer model snapshot: {} vehicle models", all.len());
    let _ = writeln!(t, "# hash  index  type(+0x1dc)  groupA(+0x3da&31)  groupB(+0x118)  name  | text in the info (offset:text)");
    for v in &all {
        let mut info = vec![0u8; DUMP];
        let text = if read_bytes(v.info, &mut info) {
            inline_text(&info).into_iter().map(|(o, s)| format!("{o:#x}:{s}")).collect::<Vec<_>>().join(" ")
        } else {
            "(unreadable)".to_string()
        };
        let _ = writeln!(
            t,
            "{:#018x} {:6} {:4} {:3} {:#10x}  {}  | {text}",
            v.hash,
            v.index,
            v.kind,
            v.group_a,
            v.group_b,
            vehicle_name(v.hash)
        );
    }
    let kinds: Vec<String> = vehicle_kinds().into_iter().map(|(k, n)| format!("{k} {} ({n})", vehicle_kind_label(k))).collect();
    let _ = writeln!(t, "\n# type numbers: {}", kinds.join(", "));
    for v in all.iter().take(4) {
        let mut info = vec![0u8; DUMP];
        if !read_bytes(v.info, &mut info) {
            continue;
        }
        let _ = writeln!(t, "\n# info of {:#018x} ({}), {DUMP:#x} bytes", v.hash, vehicle_name(v.hash));
        for (row, chunk) in info.chunks(16).enumerate() {
            let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
            let ascii: String = chunk.iter().map(|&b| if (0x20..0x7F).contains(&b) { b as char } else { '.' }).collect();
            let _ = writeln!(t, "{:04x}: {}  {ascii}", row * 16, hex.join(" "));
        }
    }
    let _ = std::fs::create_dir_all(out_dir());
    std::fs::write(out_dir().join("model-snapshot.txt"), t).map_err(|e| format!("model-snapshot.txt: {e}"))?;
    log(&format!("model snapshot: {} vehicle models written to model-snapshot.txt", all.len()));
    Ok(format!("snapshot saved: {} vehicles", all.len()))
}

/// Models seen made, as hashes: those noted this run (looked up once each) and those kept from earlier
/// runs in `seen-vehicles.txt`; the motorcycle cheat's own left out.
fn seen_models() -> Vec<u64> {
    static KNOWN: Mutex<Option<(Vec<u64>, Vec<u32>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let (models, looked) = known.get_or_insert_with(|| {
        let kept = std::fs::read_to_string(out_dir().join("seen-vehicles.txt"))
            .map(|t| t.lines().filter_map(|l| u64::from_str_radix(l.trim().trim_start_matches("0x"), 16).ok()).collect())
            .unwrap_or_default();
        (kept, Vec::new())
    });
    let motorcycle = GAME.get().and_then(|g| g.vehicle_code(CHEAT_VEHICLES + VEHICLE_CHEATS - 1)).map(|c| c.0);
    let mut added = false;
    for slot in &SEEN_INDICES {
        let index = slot.load(Ordering::Relaxed);
        if index == 0 {
            break;
        }
        if looked.contains(&index) {
            continue;
        }
        looked.push(index);
        if let Some(hash) = model_hash(index)
            && !models.contains(&hash)
            && Some(hash) != motorcycle
        {
            models.push(hash);
            added = true;
        }
    }
    if added {
        let text: String = models.iter().map(|m| format!("{m:#018x}\n")).collect();
        let _ = std::fs::create_dir_all(out_dir());
        let _ = std::fs::write(out_dir().join("seen-vehicles.txt"), text);
    }
    models.clone()
}

/// OdysseyVI 1.1.3B43: a model's built-in entry ([`vehicles::VEHICLES`]): model name, name shown, class.
fn vehicle_entry(model: u64) -> Option<(&'static str, &'static str, &'static str)> {
    vehicles::VEHICLES.iter().find(|v| v.0 == model).map(|v| (v.1, v.2, v.3))
}

/// A model's name from `vehicle-names.txt` (lines of `0x<hash> <name>`, beside the log), else the
/// built-in name (1.1.3B43: every vehicle's, from the community's tables), else "Vehicle" and the
/// hash's last four digits.
fn vehicle_name(model: u64) -> String {
    static NAMES: OnceLock<Vec<(u64, String)>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        std::fs::read_to_string(out_dir().join("vehicle-names.txt"))
            .map(|t| {
                t.lines()
                    .filter_map(|l| {
                        let (h, name) = l.trim().split_once(char::is_whitespace)?;
                        Some((u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()?, name.trim().to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    names
        .iter()
        .find(|(h, _)| *h == model)
        .map(|(_, n)| n.clone())
        .or_else(|| vehicle_entry(model).map(|(_, shown, _)| shown.to_string()))
        .unwrap_or_else(|| format!("Vehicle {:04X}", model & 0xFFFF))
}

/// Logs, every 10 s, the call sites whose counts changed since the last look.
fn census_log() {
    let mut last = [0u64; 64];
    let mut stopped_last = 0;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(10));
        let mut parts = Vec::new();
        for (i, (k, n)) in CENSUS.iter().enumerate() {
            let (key, count) = (k.load(Ordering::Relaxed), n.load(Ordering::Relaxed));
            if key != 0 && count != last[i] {
                let name = CENSUS_NAMES.get((key >> 48) as usize).copied().unwrap_or("?");
                parts.push(format!("{name} from +{:#x} x{}", key & 0xFFFF_FFFF_FFFF, count - last[i]));
                last[i] = count;
            }
        }
        let stopped = CENSUS_STOPPED.load(Ordering::Relaxed);
        if !parts.is_empty() || stopped != stopped_last {
            log(&format!("vehicles, last 10 s: {}; stopped by No traffic: {}", parts.join(", "), stopped - stopped_last));
            stopped_last = stopped;
        }
    }
}

/// OdysseyVI 1.1.3B33: [`POP_OFF`]'s bits past the seven groups: no traffic, no people. Set from the
/// launcher only (`VICTORY_TRAINER_NO_TRAFFIC`, `VICTORY_TRAINER_NO_PEOPLE`, `VICTORY_TRAINER_EMPTY`): the
/// in-game menu's page for them is gone.
const POP_TRAFFIC: u32 = 1 << POP_GROUPS;
const POP_PEOPLE: u32 = 1 << (POP_GROUPS + 1);
/// Everything held empty.
const POP_ALL: u32 = (1 << (POP_GROUPS + 2)) - 1;

/// OdysseyVI 1.1.3B33: the two floats each of the title's traffic and people density getters multiplies
/// (this frame's density, set back to 1 every frame and lowered by scripts, and the zone's), found in
/// their own code; and whether each has been called yet (logged once).
static TRAFFIC_READS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static PEOPLE_READS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static GETTERS_SEEN: AtomicU32 = AtomicU32::new(0);

/// The getters' answer: 0 while held empty, else the product the title's getter worked out.
fn density_product(reads: &[AtomicU64; 2], off: u32, seen: u32, what: &str) -> f32 {
    let (a, b) = (reads[0].load(Ordering::Relaxed) as usize, reads[1].load(Ordering::Relaxed) as usize);
    // SAFETY: two floats in the image's data, found in the title's own getter, read as it did.
    let title = if a == 0 || b == 0 {
        1.0
    } else {
        unsafe { (a as *const f32).read_volatile() * (b as *const f32).read_volatile() }
    };
    if GETTERS_SEEN.fetch_or(seen, Ordering::Relaxed) & seen == 0 {
        log(&format!("{what} density first asked for: the title has {title}"));
    }
    if POP_OFF.load(Ordering::Relaxed) & off != 0 { 0.0 } else { title }
}

extern "win64" fn traffic_density() -> f32 {
    density_product(&TRAFFIC_READS, POP_TRAFFIC, 1, "traffic")
}

extern "win64" fn people_density() -> f32 {
    density_product(&PEOPLE_READS, POP_PEOPLE, 2, "people")
}

/// OdysseyVI 1.1.3B30: the density array the title's getter reads (its first float at +8).
static DENSITY_ARRAY: AtomicU64 = AtomicU64::new(0);

/// Takes the place of the title's density getter ([`Site::DensityGet`]): a group held empty
/// ([`POP_OFF`]) reads 0 whatever the title set this frame, the others what the title has. Writing 0
/// through the title's setter (1.1.3B28) did little: the title sets the array back to 1 every frame,
/// and its population code read it after that.
extern "win64" fn density_get(group: i32) -> f32 {
    if !(0..POP_GROUPS as i32).contains(&group) {
        return 1.0;
    }
    if POP_OFF.load(Ordering::Relaxed) & (1 << group) != 0 {
        return 0.0;
    }
    let array = DENSITY_ARRAY.load(Ordering::Relaxed) as usize;
    if array == 0 {
        return 1.0;
    }
    // SAFETY: the title's array of seven floats (found in its getter's own code), read as its getter did.
    unsafe { ((array + 8 + group as usize * 4) as *const f32).read_volatile() }
}

/// OdysseyVI 1.1.3B28: the spawn groups (0..=6) held at no density every frame, a bit each
/// (`VICTORY_TRAINER_EMPTY=1` at the start: all of them). 1.1.3B33: and [`POP_TRAFFIC`], [`POP_PEOPLE`].
static POP_OFF: AtomicU32 = AtomicU32::new(0);
const POP_GROUPS: u32 = 7;

/// A byte pattern: `Some(b)` must match, `None` is any byte.
fn parse(pattern: &str) -> Option<Vec<Option<u8>>> {
    pattern
        .split_ascii_whitespace()
        .map(|t| if t == "??" { Some(None) } else { u8::from_str_radix(t, 16).ok().map(Some) })
        .collect()
}

/// Offsets in `bytes` where `pattern` matches, at most `most` of them.
fn find(pattern: &[Option<u8>], bytes: &[u8], most: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let Some(first) = pattern.first().copied().flatten() else { return out };
    if bytes.len() < pattern.len() {
        return out;
    }
    let last = bytes.len() - pattern.len();
    let mut i = 0;
    while i <= last {
        match bytes[i..=last].iter().position(|&b| b == first) {
            None => break,
            Some(p) => i += p,
        }
        if pattern.iter().zip(&bytes[i..]).all(|(p, b)| p.is_none_or(|p| p == *b)) {
            out.push(i);
            if out.len() >= most {
                break;
            }
        }
        i += 1;
    }
    out
}

#[derive(Default)]
struct Sites {
    found: [Option<usize>; SITES],
    missing: Vec<String>,
}

impl Sites {
    fn get(&self, site: Site) -> Option<usize> {
        self.found[site as usize]
    }
    fn has(&self, sites: &[Site]) -> bool {
        sites.iter().all(|s| self.get(*s).is_some())
    }
    fn count(&self) -> usize {
        self.found.iter().flatten().count()
    }
}

/// The sites in `code` (offset in the image, bytes of an executable section).
fn resolve(code: &[(usize, &[u8])], image_size: usize) -> Sites {
    let mut sites = Sites::default();
    for place in PLACES {
        let Some(pattern) = parse(place.pattern) else {
            sites.missing.push(format!("{}: pattern does not read", place.what));
            continue;
        };
        let mut hits = Vec::new();
        for &(start, bytes) in code {
            for offset in find(&pattern, bytes, 2) {
                hits.push((start, bytes, start + offset));
            }
            if hits.len() > 1 {
                break;
            }
        }
        if hits.len() != 1 {
            let why = if hits.is_empty() { "is not there" } else { "is there more than once" };
            sites.missing.push(format!("{}: its code {why}", place.what));
            continue;
        }
        let (start, bytes, at) = hits[0];
        let here = &bytes[at - start..];
        let u32_at = |offset: usize| -> Option<u32> {
            Some(u32::from_le_bytes(here.get(offset..offset + 4)?.try_into().ok()?))
        };
        let taken: Option<Vec<(Site, usize)>> = place
            .takes
            .iter()
            .map(|&(site, take)| {
                let value = match take {
                    Take::At(offset) => at + offset,
                    Take::Back(offset) => at.checked_sub(offset).filter(|s| s % 16 == 0)?,
                    Take::Rel { at: disp, next } => {
                        let target = (at + next) as i64 + i64::from(u32_at(disp)? as i32);
                        usize::try_from(target).ok().filter(|t| *t > 0 && *t < image_size)?
                    }
                    Take::Number(offset) => u32_at(offset)? as usize,
                };
                Some((site, value))
            })
            .collect();
        match taken {
            Some(taken) => taken.into_iter().for_each(|(site, value)| sites.found[site as usize] = Some(value)),
            None => sites.missing.push(format!("{}: it does not lead where it should", place.what)),
        }
    }
    sites
}

// ---------------------------------------------------------------------------------------------------------
// Memory of the title, read and written through the system so a page that is not there fails the call
// instead of the process.

fn read_bytes(address: usize, out: &mut [u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut done = 0usize;
    // SAFETY: the system checks the source; `out` is ours.
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), address as *const _, out.as_mut_ptr().cast(), out.len(), &mut done)
    };
    ok != 0 && done == out.len()
}

fn write_bytes(address: usize, bytes: &[u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut done = 0usize;
    // SAFETY: the system checks the target.
    let ok = unsafe {
        WriteProcessMemory(GetCurrentProcess(), address as *const _, bytes.as_ptr().cast(), bytes.len(), &mut done)
    };
    ok != 0 && done == bytes.len()
}

fn read_u32(address: usize) -> Option<u32> {
    let mut b = [0u8; 4];
    read_bytes(address, &mut b).then(|| u32::from_le_bytes(b))
}

fn read_u64(address: usize) -> Option<u64> {
    let mut b = [0u8; 8];
    read_bytes(address, &mut b).then(|| u64::from_le_bytes(b))
}

// ---------------------------------------------------------------------------------------------------------
// The work on the title's thread.

#[repr(C)]
struct Closure {
    data: *mut u32,
    call: unsafe extern "win64" fn(*mut u32),
    copy: unsafe extern "win64" fn(*mut u32, *const u32),
    drop: unsafe extern "win64" fn(*mut u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    Cheat(u32),
    Wanted(i32),
    WantedUp,
    Hours(i32),
    ClockPausedFlip,
    WeatherFree,
    /// The calls in `call.txt` (the script hook).
    Calls,
    /// A vehicle cheat (7..=15), once its model has loaded.
    Vehicle(u32),
    /// OdysseyVI 1.1.3B35: a vehicle by its model (the title's 64-bit model name hash), once loaded.
    Model(u64),
}


struct Game {
    base: usize,
    size: usize,
    sites: Sites,
    cheats_update: unsafe extern "win64" fn(),
    defer: unsafe extern "win64" fn(u32, *const Closure),
}

static GAME: OnceLock<Game> = OnceLock::new();
static QUEUE: Mutex<VecDeque<Request>> = Mutex::new(VecDeque::new());
static FRAMES: AtomicU64 = AtomicU64::new(0);
static BROKEN: AtomicBool = AtomicBool::new(false);
static NEVER_WANTED: AtomicBool = AtomicBool::new(false);
static NEXT_VEHICLE: AtomicU32 = AtomicU32::new(0);
static LAST_WANTED: AtomicI32 = AtomicI32::new(-1);
static TICKET: AtomicU64 = AtomicU64::new(0);
/// God mode: the health cheat again every [`GOD_EVERY`] frames.
static GOD: AtomicBool = AtomicBool::new(false);
const GOD_EVERY: u64 = 20;
/// The vehicle waiting for its model: what was asked for (a cheat or a model) and the frames it may still wait.
static VEHICLE_WAIT: Mutex<Option<(Request, u32)>> = Mutex::new(None);
const VEHICLE_FRAMES: u32 = 600;
/// Each model's streaming request, made once and kept (so the model stays wanted).
static VEHICLE_REQUESTS: Mutex<Vec<(u64, usize)>> = Mutex::new(Vec::new());
/// What the last action did, for the menu.
static STATUS: Mutex<String> = Mutex::new(String::new());
/// The clock as the trainer left it (for the menu's On/Off).
static CLOCK_STOPPED: AtomicBool = AtomicBool::new(false);
/// The script hook: each native's hash and its address in the image (as an offset).
static NATIVES: OnceLock<std::collections::HashMap<u64, usize>> = OnceLock::new();

/// The title's script command call context ([`NATIVES`]); room past the three known fields, zeroed.
#[repr(C)]
struct Context {
    args: *mut u64,
    result: *mut u64,
    count: i32,
    rest: [u8; 0xF4],
}

/// The natives in the executable code: hash and offset of the function (see the module's notes).
fn find_natives(code: &[(usize, &[u8])]) -> std::collections::HashMap<u64, usize> {
    let mut out = std::collections::HashMap::new();
    for &(rva, bytes) in code {
        let mut i = 0;
        while i + 13 <= bytes.len() {
            if bytes[i] == 0x48 && bytes[i + 1] == 0xB9 && bytes[i + 10..i + 13] == [0x48, 0x89, 0x08] {
                let hash = u64::from_le_bytes(bytes[i + 2..i + 10].try_into().unwrap());
                let from = i.saturating_sub(0x400);
                if let Some(start) = bytes[from..i].windows(4).rposition(|w| w == [0x83, 0x79, 0x10, 0x00]) {
                    out.entry(hash).or_insert(rva + from + start);
                }
                i += 13;
            } else {
                i += 1;
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------
// OdysseyVI 1.1.3B39: the script-command recorder (launcher only: `VICTORY_TRAINER_RECORD=1`). Every
// native found is routed, at its first check (`cmp dword [rcx+0x10], 0` and the instruction after it),
// through a small stub that tells [`record_call`] which native and its call context, then runs the two
// instructions and goes on. Each native's calls are counted; the first [`RECORD_FIRST`] of each are
// written out with their arguments (`script-calls.txt`, a background thread every 2 s), and the counts
// every 10 s (`script-call-counts.txt`). Ctrl+F10 puts a numbered marker in both the calls and the log,
// to line up with what was happening in the game.

/// The calls of each native written out in full.
const RECORD_FIRST: u32 = 20;
/// The arguments written out per call.
const RECORD_ARGS: usize = 6;
/// The natives routed, by the number their stub passes.
static REC_HASHES: OnceLock<Vec<u64>> = OnceLock::new();
static REC_COUNTS: OnceLock<Vec<AtomicU32>> = OnceLock::new();
static MARKS: AtomicU32 = AtomicU32::new(0);
const REC_MARK: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Rec {
    what: u32,
    frame: u64,
    count: i32,
    args: [u64; RECORD_ARGS],
}

static REC_QUEUE: Mutex<Vec<Rec>> = Mutex::new(Vec::new());

/// Called by a native's recorder stub with the native's number and its call context.
extern "win64" fn record_call(what: u32, ctx: usize) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(counter) = REC_COUNTS.get().and_then(|c| c.get(what as usize)) else { return };
        let n = counter.fetch_add(1, Ordering::Relaxed);
        if n >= RECORD_FIRST {
            return;
        }
        let Some(count) = read_u32(ctx + 0x10).map(|c| c as i32) else { return };
        if count < 0 {
            // The title asking the native for its hash (not a call): not counted.
            counter.fetch_sub(1, Ordering::Relaxed);
            return;
        }
        let mut args = [0u64; RECORD_ARGS];
        if count > 0
            && let Some(at) = read_u64(ctx)
        {
            let k = (count as usize).min(RECORD_ARGS);
            let mut b = [0u8; RECORD_ARGS * 8];
            if read_bytes(at as usize, &mut b[..k * 8]) {
                for (i, a) in args.iter_mut().enumerate().take(k) {
                    *a = u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap_or_default());
                }
            }
        }
        let rec = Rec { what, frame: FRAMES.load(Ordering::Relaxed), count, args };
        REC_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(rec);
    }));
}

/// Ctrl+F10 with the recorder on: a numbered marker in the calls and the log.
fn record_mark() {
    if REC_COUNTS.get().is_none() {
        set_status("Markers need \"Record script commands\" on in the launcher");
        return;
    }
    let n = MARKS.fetch_add(1, Ordering::Relaxed) + 1;
    let frame = FRAMES.load(Ordering::Relaxed);
    REC_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(Rec { what: REC_MARK, frame, count: n as i32, args: [0; RECORD_ARGS] });
    log(&format!("MARK {n} (frame {frame})"));
    set_status(&format!("Marker {n} placed: note what just happened"));
}

/// An argument as the title may have meant it: a whole number, a float, or (64-bit) a hash or address.
fn show_arg(v: u64) -> String {
    let high = v >> 32;
    if high != 0 && high != 0xFFFF_FFFF {
        return format!("{v:#x}");
    }
    let i = v as u32 as i32;
    let f = f32::from_bits(v as u32);
    let float_like = f.is_finite() && f != 0.0 && (1e-3..1e7).contains(&f.abs()) && i.unsigned_abs() > 0x10000;
    if float_like { format!("{f}f") } else { i.to_string() }
}

fn record_writer() {
    use std::io::Write as _;
    let dir = out_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut rounds = 0u32;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        rounds += 1;
        let recs = std::mem::take(&mut *REC_QUEUE.lock().unwrap_or_else(|e| e.into_inner()));
        let (Some(hashes), Some(counts)) = (REC_HASHES.get(), REC_COUNTS.get()) else { continue };
        if !recs.is_empty() {
            let mut text = String::new();
            for r in &recs {
                if r.what == REC_MARK {
                    text.push_str(&format!("frame {:>8}  ===== MARK {} =====\n", r.frame, r.count));
                    continue;
                }
                let Some(hash) = hashes.get(r.what as usize) else { continue };
                let k = (r.count.max(0) as usize).min(RECORD_ARGS);
                let args: Vec<String> = r.args[..k].iter().map(|&a| show_arg(a)).collect();
                let more = if r.count as usize > RECORD_ARGS { format!(" (+{} more)", r.count as usize - RECORD_ARGS) } else { String::new() };
                text.push_str(&format!("frame {:>8}  {hash:#018x}({}){more}\n", r.frame, args.join(", ")));
            }
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("script-calls.txt")) {
                let _ = f.write_all(text.as_bytes());
            }
        }
        if rounds % 5 == 0 {
            let mut list: Vec<(u32, u64)> =
                counts.iter().zip(hashes).map(|(c, h)| (c.load(Ordering::Relaxed), *h)).filter(|(c, _)| *c > 0).collect();
            list.sort_unstable_by(|a, b| b.0.cmp(&a.0));
            let mut text = format!("# calls of each script command so far (frame {}), most first\n", FRAMES.load(Ordering::Relaxed));
            for (c, h) in list {
                text.push_str(&format!("{h:#018x} {c}\n"));
            }
            let _ = std::fs::write(dir.join("script-call-counts.txt"), text);
        }
    }
}

/// The recorder's stub for native number `what` whose first check is at `at`: `orig` its replaced bytes
/// (7: the check and a `mov r64, rcx`; or 6: the check and a short `js`, rewritten as a long one).
fn record_stub(stub: usize, what: u32, at: usize, orig: &[u8]) -> Option<Vec<u8>> {
    stub_code(stub, record_call as extern "win64" fn(u32, usize) as usize, what, at, orig)
}

/// A stub at `stub` that calls `func(what, call context)` (an `extern "win64" fn(u32, usize)`), keeping
/// the registers a command's code may still need, then runs `orig` (the command's first check and the
/// instruction after it, taken from `at`) and goes on after them (OdysseyVI 1.1.3B43: split out of
/// [`record_stub`] for the script features' hook).
fn stub_code(stub: usize, func: usize, what: u32, at: usize, orig: &[u8]) -> Option<Vec<u8>> {
    let mut c = vec![
        0x50, // push rax
        0x51, // push rcx
        0x52, // push rdx
        0x41, 0x50, // push r8
        0x41, 0x51, // push r9
        0x41, 0x52, // push r10
        0x41, 0x53, // push r11
        0x48, 0x89, 0xE0, // mov rax, rsp
        0x48, 0x83, 0xE4, 0xF0, // and rsp, -16
        0x48, 0x83, 0xEC, 0x30, // sub rsp, 0x30
        0x48, 0x89, 0x44, 0x24, 0x28, // mov [rsp+0x28], rax
        0x48, 0x89, 0xCA, // mov rdx, rcx
        0xB9, // mov ecx, what
    ];
    c.extend(what.to_le_bytes());
    c.extend([0x48, 0xB8]); // mov rax, func
    c.extend((func as u64).to_le_bytes());
    c.extend([
        0xFF, 0xD0, // call rax
        0x48, 0x8B, 0x64, 0x24, 0x28, // mov rsp, [rsp+0x28]
        0x41, 0x5B, // pop r11
        0x41, 0x5A, // pop r10
        0x41, 0x59, // pop r9
        0x41, 0x58, // pop r8
        0x5A, // pop rdx
        0x59, // pop rcx
        0x58, // pop rax
    ]);
    match orig.len() {
        7 => c.extend(orig),
        6 => {
            // cmp dword [rcx+0x10], 0 ; js <target> as a 32-bit jump.
            let target = (at + 6).wrapping_add_signed(orig[5] as i8 as isize);
            c.extend(&orig[..4]);
            let next = stub + c.len() + 6;
            let rel = i32::try_from(target as i64 - next as i64).ok()?;
            c.extend([0x0F, 0x88]);
            c.extend(rel.to_le_bytes());
        }
        _ => return None,
    }
    c.extend([0xFF, 0x25, 0, 0, 0, 0]); // jmp [rip+0]
    c.extend(((at + orig.len()) as u64).to_le_bytes());
    Some(c)
}

/// Routes every native whose first check is one of the two known shapes through its recorder stub.
///
/// # Safety
/// At install: the image mapped at `base`, nothing of the title running yet.
unsafe fn record_install(base: usize, image_size: usize, natives: &std::collections::HashMap<u64, usize>) -> Result<usize, String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    const STUB: usize = 128;
    let mut list: Vec<(usize, u64)> = natives.iter().map(|(h, rva)| (*rva, *h)).collect();
    list.sort_unstable();
    // The ones of a known shape, with the bytes the stub takes over.
    let mut chosen: Vec<(usize, u64, Vec<u8>)> = Vec::new();
    for (rva, hash) in list {
        let at = base + rva;
        let mut b = [0u8; 7];
        if !read_bytes(at, &mut b) || b[..4] != [0x83, 0x79, 0x10, 0x00] {
            continue;
        }
        if (b[4] == 0x48 || b[4] == 0x49) && b[5] == 0x89 && b[6] & 0xF8 == 0xC8 {
            chosen.push((at, hash, b.to_vec()));
        } else if b[4] == 0x78 {
            chosen.push((at, hash, b[..6].to_vec()));
        }
    }
    if chosen.is_empty() {
        return Err("no natives of a known shape".into());
    }
    let room = crate::code_stubs::near_sized(base + image_size / 2, chosen.len() * STUB).ok_or("no memory near the game's code")?;
    let mut hashes = Vec::with_capacity(chosen.len());
    let mut patches = Vec::with_capacity(chosen.len());
    for (at, hash, orig) in &chosen {
        let what = hashes.len() as u32;
        let stub = room + what as usize * STUB;
        let Some(code) = record_stub(stub, what, *at, orig) else { continue };
        let Some(jump) = crate::code_stubs::jump(*at, stub) else { continue };
        if code.len() > STUB {
            continue;
        }
        // SAFETY: our fresh memory, this stub's own slot.
        unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, code.len()) };
        let mut patch = vec![0x90u8; orig.len()];
        patch[..5].copy_from_slice(&jump);
        patches.push((*at, patch));
        hashes.push(*hash);
    }
    let counts: Vec<AtomicU32> = (0..hashes.len()).map(|_| AtomicU32::new(0)).collect();
    let n = hashes.len();
    let _ = REC_HASHES.set(hashes);
    let _ = REC_COUNTS.set(counts);
    // SAFETY: our stubs are complete; now each native's first two instructions (whole ones, a jump here),
    // made writable for the write; nothing of the title runs yet.
    unsafe {
        FlushInstructionCache(GetCurrentProcess(), room as *const _, n * STUB);
        for (at, patch) in &patches {
            let mut old = 0;
            if VirtualProtect(*at as *const _, patch.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return Err("Windows wouldn't make the game's code writable".into());
            }
            std::ptr::copy_nonoverlapping(patch.as_ptr(), *at as *mut u8, patch.len());
            VirtualProtect(*at as *const _, patch.len(), old, &mut old);
        }
        FlushInstructionCache(GetCurrentProcess(), std::ptr::null(), 0);
    }
    let _ = std::thread::Builder::new().name("victory-trainer-record".into()).spawn(record_writer);
    Ok(n)
}

/// One line of `call.txt`: the hash and the arguments, as the title takes them (8 bytes each).
fn parse_call(line: &str) -> Option<(u64, Vec<u64>)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (head, mut rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let hash = u64::from_str_radix(head.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()?;
    let mut args = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if let Some(text) = rest.strip_prefix('"') {
            let end = text.find('"')?;
            // Kept for the life of the process: the title may hold on to it.
            let c = std::ffi::CString::new(&text[..end]).ok()?;
            args.push(c.into_raw() as u64);
            rest = &text[end + 1..];
            continue;
        }
        let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let value = if word.contains('.') {
            u64::from(word.parse::<f32>().ok()?.to_bits())
        } else if let Some(h) = word.strip_prefix("0x") {
            u64::from_str_radix(h, 16).ok()?
        } else {
            word.parse::<i64>().ok()? as u64
        };
        args.push(value);
        rest = after;
    }
    Some((hash, args))
}

fn out_dir() -> PathBuf {
    std::env::temp_dir().join("odyssey-trainer")
}

fn log(line: &str) {
    use std::io::Write as _;
    tracing::info!("trainer: {line}");
    let dir = out_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("log.txt")) {
        let _ = writeln!(f, "{line}");
    }
}

/// OdysseyVI 1.1.3B41: a matrix's position row (16 bytes) on the whole map, as the title reads it: x and y
/// within a 32 m square, plus 32 times the square's number (the fourth float's low and high halves, as
/// signed 16-bit numbers); z as it is.
fn world_position(row: &[u8; 16]) -> Option<(f32, f32, f32)> {
    let f = |i: usize| f32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap_or_default());
    let square_x = i16::from_le_bytes([row[12], row[13]]) as f32;
    let square_y = i16::from_le_bytes([row[14], row[15]]) as f32;
    let (x, y, z) = (f(0) + square_x * 32.0, f(1) + square_y * 32.0, f(2));
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some((x, y, z))
}

/// OdysseyVI 1.1.3B41: the player's spot added to `saved-spots.txt` (for teleporting, once it's in).
fn save_spot() -> Result<String, String> {
    use std::io::Write as _;
    let (x, y, z) = GAME.get().and_then(Game::position).ok_or("the player's position isn't readable")?;
    let n = std::fs::read_to_string(out_dir().join("saved-spots.txt")).map(|t| t.lines().count()).unwrap_or(0) + 1;
    let line = format!("Spot {n}  X {x:.1}  Y {y:.1}  Z {z:.1}");
    let _ = std::fs::create_dir_all(out_dir());
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out_dir().join("saved-spots.txt"))
        .map_err(|e| format!("saved-spots.txt: {e}"))?;
    writeln!(f, "{line}").map_err(|e| format!("saved-spots.txt: {e}"))?;
    log(&format!("saved spot: {line}"));
    Ok(format!("Saved: {line}"))
}

impl Game {
    fn at(&self, site: Site) -> Option<usize> {
        self.sites.get(site).map(|rva| self.base + rva)
    }

    /// The player's position (the ped's matrix, its fourth row), read through the system. 1.1.3B41: on
    /// the whole map: the row holds a position within a 32 m square and, in its fourth float's two
    /// halves, which square (the title's own reading of it, `local + square * 32`, see [`world_position`]).
    fn position(&self) -> Option<(f32, f32, f32)> {
        let ped = self.ped()?;
        let mut b = [0u8; 16];
        if !read_bytes(ped + PED_POSITION_AT, &mut b) {
            return None;
        }
        world_position(&b)
    }

    fn ped(&self) -> Option<usize> {
        let ped = read_u64(self.at(Site::PlayerPed)?)? as usize;
        (ped > 0x10000).then_some(ped)
    }

    fn clock(&self) -> Option<(i32, i32, i32)> {
        let at = self.at(Site::ClockTime)?;
        let n = |i: usize| read_u32(at + i * 4).map(|v| v as i32);
        let (h, m, s) = (n(0)?, n(1)?, n(2)?);
        ((0..24).contains(&h) && (0..60).contains(&m) && (0..60).contains(&s)).then_some((h, m, s))
    }

    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn wanted_level(&self, ped: usize) -> Option<i32> {
        // SAFETY: the address of the title's function, found by its pattern.
        let get: unsafe extern "win64" fn(u32) -> usize = unsafe { std::mem::transmute(self.at(Site::WantedGet)?) };
        let id = read_u32(ped + ENTITY_ID_AT)?;
        // SAFETY: the title's own lookup, as its wanted-level function calls it.
        let state = unsafe { get(id) };
        if state < 0x10000 {
            return None;
        }
        read_u32(state + self.sites.get(Site::WantedLevelAt)?).map(|l| l as i32)
    }

    /// A function called at `at` (an `E8` there), if it's in the image.
    fn call_target(&self, at: usize) -> Option<usize> {
        let mut b = [0u8; 5];
        if !read_bytes(at, &mut b) || b[0] != 0xE8 {
            return None;
        }
        let target = (at + 5).wrapping_add_signed(i32::from_le_bytes(b[1..].try_into().ok()?) as isize);
        (self.base..self.base + self.size).contains(&target).then_some(target)
    }

    /// Vehicle cheat `number`'s model and its spawner's three helpers (model to index, request, loaded?),
    /// from the cheat's own code.
    fn vehicle_code(&self, number: u32) -> Option<(u64, usize, usize, usize)> {
        let table = self.at(Site::CheatTable)?;
        let handler = read_u64(table + number as usize * 8)? as usize;
        let mut code = [0u8; 0x40];
        if !read_bytes(handler, &mut code) {
            return None;
        }
        let i = code.windows(2).position(|w| w == [0x48, 0xB9])?;
        let model = u64::from_le_bytes(code.get(i + 2..i + 10)?.try_into().ok()?);
        let spawn = self.call_target(handler + i + 10)?;
        Some((model, self.call_target(spawn + 0x22)?, self.call_target(spawn + 0x81)?, self.call_target(spawn + 0x89)?))
    }

    /// The title's vehicle spawner and its helpers (model to index, streaming request, loaded?), from the
    /// motorcycle cheat's code (every vehicle cheat calls the same spawner).
    fn spawner(&self) -> Option<(usize, usize, usize, usize)> {
        let table = self.at(Site::CheatTable)?;
        let handler = read_u64(table + (CHEAT_VEHICLES + VEHICLE_CHEATS - 1) as usize * 8)? as usize;
        let mut code = [0u8; 0x40];
        if !read_bytes(handler, &mut code) {
            return None;
        }
        let i = code.windows(2).position(|w| w == [0x48, 0xB9])?;
        let spawn = self.call_target(handler + i + 10)?;
        Some((spawn, self.call_target(spawn + 0x22)?, self.call_target(spawn + 0x81)?, self.call_target(spawn + 0x89)?))
    }

    /// Whether vehicle cheat `number`'s model is in memory, asking for it (once, kept) if not.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn vehicle_ready(&self, number: u32) -> Result<bool, String> {
        let (model, ..) = self.vehicle_code(number).ok_or("the vehicle cheat's code isn't what was expected")?;
        // SAFETY: forwarded.
        unsafe { self.model_ready(model) }
    }

    /// Whether `model` is in memory, asking for it (once, kept) if not.
    ///
    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn model_ready(&self, model: u64) -> Result<bool, String> {
        let (_, index_of, request, loaded) = self.spawner().ok_or("the title's vehicle spawner wasn't found")?;
        let mut requests = VEHICLE_REQUESTS.lock().unwrap_or_else(|e| e.into_inner());
        let held = match requests.iter().find(|(m, _)| *m == model) {
            Some(&(_, at)) => at,
            None => {
                // SAFETY: the title's functions, found in its cheat's code, called as its spawner calls them.
                let index_of: unsafe extern "win64" fn(u64, *mut u32, u32) = unsafe { std::mem::transmute(index_of) };
                let mut index = 0x3f_ffffu32;
                unsafe { index_of(model, &mut index, 0) };
                if index & 0x3f_ffff == 0x3f_ffff {
                    return Err(format!("the model {model:#x} isn't known to the game"));
                }
                // Room for the request (the title's takes 2 bytes), kept for good.
                let at = Box::leak(Box::new([0u64; 8])).as_mut_ptr() as usize;
                let request: unsafe extern "win64" fn(usize, u32) -> usize = unsafe { std::mem::transmute(request) };
                unsafe { request(at, index) };
                requests.push((model, at));
                at
            }
        };
        let loaded: unsafe extern "win64" fn(usize) -> bool = unsafe { std::mem::transmute(loaded) };
        // SAFETY: as above, with the request the title's function made.
        Ok(unsafe { loaded(held) })
    }

    /// Spawns `model` in front of the player through the title's own spawner (the vehicle cheats' one).
    ///
    /// # Safety
    /// On the title's thread, from the deferred call, the model loaded.
    unsafe fn spawn_model(&self, model: u64) -> Result<(), String> {
        let (spawn, ..) = self.spawner().ok_or("the title's vehicle spawner wasn't found")?;
        // SAFETY: the title's spawner, which takes the model's hash, as its cheats call it.
        let spawn: unsafe extern "win64" fn(u64) = unsafe { std::mem::transmute(spawn) };
        unsafe { spawn(model) };
        // Every spawn named in the log with its whole model hash, so names found in the game can be
        // added (vehicle-names.txt now, built into later versions).
        log(&format!("spawned {} = model {model:#018x}", vehicle_name(model)));
        // OdysseyVI 1.1.3B43: into its driver's seat, with "Get in after spawning" on (Kerosene's way).
        script::spawned(model);
        Ok(())
    }

    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn perform(&self, request: Request) -> Result<String, String> {
        let missing = || "the title's code for it was not found".to_string();
        match request {
            Request::Cheat(number) => {
                if number >= CHEATS {
                    return Err(format!("cheat {number}: the table has {CHEATS}"));
                }
                self.ped().ok_or("no player in the world yet")?;
                let (dispatch, table) = (self.at(Site::CheatDispatch).ok_or_else(missing)?, self.at(Site::CheatTable).ok_or_else(missing)?);
                let handler = read_u64(table + number as usize * 8).unwrap_or(0) as usize;
                if !(self.base..self.base + self.size).contains(&handler) {
                    return Err(format!("cheat {number}: the table's entry is not code of the title"));
                }
                // SAFETY: the address of the title's dispatcher, found by its pattern.
                let dispatch: unsafe extern "win64" fn(*const u32) = unsafe { std::mem::transmute(dispatch) };
                // SAFETY: what the title does with a typed cheat.
                unsafe { dispatch(&number) };
                Ok(format!("cheat {number} run by the title"))
            }
            Request::Wanted(level) => {
                let level = level.clamp(0, 6);
                let ped = self.ped().ok_or("no player in the world yet")?;
                let set = self.at(Site::WantedSet).ok_or_else(missing)?;
                // SAFETY: forwarded from this function's contract.
                let now = unsafe { self.wanted_level(ped) }.ok_or("the player has no wanted state")?;
                if now == level {
                    return Ok(format!("wanted level already {level}"));
                }
                // SAFETY: the address of the title's function, found by its pattern.
                let set: unsafe extern "win64" fn(usize, i32, u32, u32, u32) = unsafe { std::mem::transmute(set) };
                // The flags the title's own two cheats pass: (0, 1, 1) to raise, (1, 1, 1) to lower.
                // SAFETY: the title's function with the player's ped, as its cheats call it.
                unsafe { set(ped, level, u32::from(level < now), 1, 1) };
                // SAFETY: forwarded from this function's contract.
                let after = unsafe { self.wanted_level(ped) }.unwrap_or(-1);
                LAST_WANTED.store(after, Ordering::Relaxed);
                Ok(format!("wanted level {now} -> {level} asked, now {after}"))
            }
            Request::WantedUp => {
                let ped = self.ped().ok_or("no player in the world yet")?;
                // SAFETY: forwarded from this function's contract.
                let now = unsafe { self.wanted_level(ped) }.ok_or("the player has no wanted state")?;
                // SAFETY: forwarded.
                unsafe { self.perform(Request::Wanted(now + 1)) }
            }
            Request::Hours(by) => {
                let (hour, minute, second) = self.clock().ok_or("the clock does not read")?;
                let set = self.at(Site::ClockSet).ok_or_else(missing)?;
                let to = (hour + by).rem_euclid(24);
                // SAFETY: the address of the title's function, found by its pattern.
                let set: unsafe extern "win64" fn(i32, i32, i32) = unsafe { std::mem::transmute(set) };
                // SAFETY: the title's own setter of the time of day, three numbers in range.
                unsafe { set(to, minute, second) };
                Ok(format!("time {hour}:{minute:02} -> {to}:{minute:02}"))
            }
            Request::ClockPausedFlip => {
                let at = self.at(Site::ClockPaused).ok_or_else(missing)?;
                let mut b = [0u8; 1];
                if !read_bytes(at, &mut b) {
                    return Err("the clock's switch does not read".into());
                }
                let paused = b[0] == 0;
                if !write_bytes(at, &[u8::from(paused)]) {
                    return Err("the clock's switch could not be written".into());
                }
                CLOCK_STOPPED.store(paused, Ordering::Relaxed);
                Ok(format!("clock {}", if paused { "stopped" } else { "running" }))
            }
            Request::Calls => {
                // OdysseyVI 1.1.3B43: each command called at its function's start (it was called at its
                // check, past the start's pushes, which its return then took off the stack).
                let natives = script::ENTRIES.get().ok_or("the commands' functions were not found")?;
                let text = std::fs::read_to_string(out_dir().join("call.txt")).map_err(|e| format!("call.txt: {e}"))?;
                let mut done = 0;
                for line in text.lines() {
                    let Some((hash, args)) = parse_call(line) else { continue };
                    let Some(&rva) = natives.get(&hash) else {
                        log(&format!("{hash:#018x}: no such native"));
                        continue;
                    };
                    let mut a = [0u64; 32];
                    let n = args.len().min(32);
                    a[..n].copy_from_slice(&args[..n]);
                    let mut result = [0u64; 4];
                    let mut ctx = Context { args: a.as_mut_ptr(), result: result.as_mut_ptr(), count: n as i32, rest: [0; 0xF4] };
                    // SAFETY: a native of the title (found by its own code), on the title's thread, with its
                    // call context; what the arguments mean is the caller's (call.txt) to get right.
                    let native: unsafe extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(self.base + rva) };
                    unsafe { native(&mut ctx) };
                    log(&format!(
                        "{hash:#018x}({}) -> {:#x} / {} / {} ; then {:#x} {:#x}",
                        args.iter().map(|v| format!("{v:#x}")).collect::<Vec<_>>().join(", "),
                        result[0],
                        result[0] as i32,
                        f32::from_bits(result[0] as u32),
                        result[1],
                        result[2]
                    ));
                    done += 1;
                }
                Ok(format!("{done} calls from call.txt"))
            }
            Request::Vehicle(number) => {
                if !(CHEAT_VEHICLES..CHEAT_VEHICLES + VEHICLE_CHEATS).contains(&number) {
                    return Err(format!("cheat {number} isn't a vehicle"));
                }
                self.ped().ok_or("no player in the world yet")?;
                // SAFETY: forwarded from this function's contract.
                if unsafe { self.vehicle_ready(number) }? {
                    // SAFETY: forwarded.
                    unsafe { self.perform(Request::Cheat(number)) }?;
                    *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    return Ok(format!("vehicle {} spawned", number - CHEAT_VEHICLES + 1));
                }
                *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = Some((request, VEHICLE_FRAMES));
                Ok(format!("vehicle {}: loading its model…", number - CHEAT_VEHICLES + 1))
            }
            Request::Model(model) => {
                self.ped().ok_or("no player in the world yet")?;
                // SAFETY: forwarded from this function's contract.
                if unsafe { self.model_ready(model) }? {
                    // SAFETY: forwarded; the model is in.
                    unsafe { self.spawn_model(model) }?;
                    *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    return Ok(format!("{} spawned", vehicle_name(model)));
                }
                *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = Some((request, VEHICLE_FRAMES));
                Ok(format!("{}: loading its model…", vehicle_name(model)))
            }
            Request::WeatherFree => {
                let clear = self.at(Site::WeatherClear).ok_or_else(missing)?;
                // SAFETY: the address of the title's function, found by its pattern.
                let clear: unsafe extern "win64" fn() = unsafe { std::mem::transmute(clear) };
                // SAFETY: the title's own function, which takes nothing.
                unsafe { clear() };
                Ok("weather runs again".into())
            }
        }
    }

    /// # Safety
    /// On the title's thread, from the deferred call.
    unsafe fn work(&self) {
        let frame = FRAMES.load(Ordering::Relaxed);
        let asked: Vec<Request> = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
        for request in asked {
            // SAFETY: forwarded from this function's contract.
            match unsafe { self.perform(request) } {
                Ok(line) => {
                    log(&format!("frame {frame}: {line}"));
                    set_status(&line);
                }
                Err(why) => {
                    log(&format!("frame {frame}: {request:?} not done: {why}"));
                    set_status(&format!("Not done: {why}"));
                }
            }
        }
        // A vehicle waiting for its model: spawned once it's in.
        let waiting = *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((asked, left)) = waiting {
            let name = match asked {
                Request::Vehicle(number) => format!("vehicle {}", number.saturating_sub(CHEAT_VEHICLES) + 1),
                Request::Model(model) => vehicle_name(model),
                _ => "vehicle".to_string(),
            };
            // SAFETY: forwarded from this function's contract.
            let ready = match asked {
                Request::Vehicle(number) => unsafe { self.vehicle_ready(number) },
                Request::Model(model) => unsafe { self.model_ready(model) },
                _ => Err("not a vehicle".to_string()),
            };
            match ready {
                Ok(true) => {
                    *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    // SAFETY: forwarded; the model is in.
                    let done = match asked {
                        Request::Vehicle(number) => unsafe { self.perform(Request::Cheat(number)) }.map(|_| ()),
                        Request::Model(model) => unsafe { self.spawn_model(model) },
                        _ => Err("not a vehicle".to_string()),
                    };
                    let line = match done {
                        Ok(()) => format!("{name} spawned"),
                        Err(why) => format!("{name} not spawned: {why}"),
                    };
                    log(&format!("frame {frame}: {line} (after {} frames)", VEHICLE_FRAMES - left));
                    set_status(&line);
                }
                Ok(false) if left > 1 => *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = Some((asked, left - 1)),
                Ok(false) => {
                    *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    let line = format!("{name}: its model didn't load");
                    log(&format!("frame {frame}: {line}"));
                    set_status(&line);
                }
                Err(why) => {
                    *VEHICLE_WAIT.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    log(&format!("frame {frame}: {name}: {why}"));
                    set_status(&format!("Not done: {why}"));
                }
            }
        }
        // God mode: health again, once a second or so.
        if GOD.load(Ordering::Relaxed) && frame % GOD_EVERY == 0 && self.ped().is_some() {
            // SAFETY: forwarded from this function's contract.
            if let Err(why) = unsafe { self.perform(Request::Cheat(CHEAT_HEALTH)) } {
                log(&format!("frame {frame}: god mode: {why}"));
            }
        }
        if NEVER_WANTED.load(Ordering::Relaxed)
            && self.sites.has(&[Site::WantedSet, Site::WantedGet, Site::WantedLevelAt, Site::PlayerPed])
            && let Some(ped) = self.ped()
            // SAFETY: forwarded from this function's contract.
            && unsafe { self.wanted_level(ped) }.is_some_and(|l| l > 0)
        {
            // SAFETY: forwarded from this function's contract.
            if let Err(why) = unsafe { self.perform(Request::Wanted(0)) } {
                log(&format!("frame {frame}: never wanted: {why}"));
            }
        }
    }
}

fn work_waits(frame: u64) -> bool {
    QUEUE.try_lock().is_ok_and(|q| !q.is_empty())
        || (frame % 30 == 0 && NEVER_WANTED.load(Ordering::Relaxed))
        || (frame % GOD_EVERY == 0 && GOD.load(Ordering::Relaxed))
        || VEHICLE_WAIT.try_lock().is_ok_and(|w| w.is_some())
}

fn set_status(line: &str) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = line.to_string();
}

/// OdysseyVI 1.1.3B39: the population's switches (bytes the title sets back to 1) and some of its
/// multipliers, for the Experimental "Traffic test switches" page: each can be held at a value every
/// frame, to find the one behind the far-away cars. (label, site, offset, a float?)
const POP_TEST: [(&str, Site, usize, bool); 14] = [
    ("Switch 1", Site::PopFlags, 0, false),
    ("Switch 2", Site::PopFlags, 1, false),
    ("Switch 3", Site::PopFlags, 2, false),
    ("Switch 4", Site::PopFlags, 3, false),
    ("Switch 5", Site::PopFlags, 4, false),
    ("Switch 6", Site::PopFlags, 5, false),
    ("Switch 7", Site::PopFlags, 6, false),
    ("Switch 8", Site::PopFlags, 7, false),
    ("Switch 9", Site::PopFlags, 8, false),
    ("Multiplier A", Site::PopFrame, 0x14, true),
    ("Multiplier B", Site::PopFrame, 0x20, true),
    ("Multiplier C", Site::PopFrame, 0x24, true),
    ("Multiplier D", Site::PopFrame, 0x34, true),
    ("Multiplier E", Site::PopFrame, 0x38, true),
];
/// Each row's hold: -1 none, else the value written every frame (0 or 1).
static POP_HOLD: [AtomicI32; 14] = [const { AtomicI32::new(-1) }; 14];

fn pop_test_at(row: usize) -> Option<(usize, bool)> {
    let (_, site, offset, float) = *POP_TEST.get(row)?;
    Some((GAME.get()?.at(site)? + offset, float))
}

fn pop_test_value(row: usize) -> String {
    match pop_test_at(row) {
        None => "not found".into(),
        Some((at, true)) => read_u32(at).map_or("?".into(), |v| format!("{:.2}", f32::from_bits(v))),
        Some((at, false)) => read_u8(at).map_or("?".into(), |v| v.to_string()),
    }
}

fn pop_test_rows() -> Vec<(String, String)> {
    POP_TEST
        .iter()
        .enumerate()
        .map(|(i, (label, ..))| {
            let held = POP_HOLD[i].load(Ordering::Relaxed);
            let value = if held < 0 { format!("game: {}", pop_test_value(i)) } else { format!("held at {held}") };
            (label.to_string(), value)
        })
        .collect()
}

/// The next hold for `row`: none, 0, then (a switch only) 1, then none again.
fn pop_test_next(row: usize) -> String {
    let Some((_, float)) = pop_test_at(row) else { return "not found in this build".into() };
    let next = match (POP_HOLD[row].load(Ordering::Relaxed), float) {
        (-1, _) => 0,
        (0, false) => 1,
        _ => -1,
    };
    POP_HOLD[row].store(next, Ordering::Relaxed);
    if next < 0 { "let go (the game's own value again)".into() } else { format!("held at {next}") }
}

/// OdysseyVI 1.1.3B41: the test page's walk-through: each row held at 0 for [`SWEEP_SECONDS`] in turn,
/// the status line saying which, the others let go; once round, all let go again.
const SWEEP_SECONDS: u64 = 8;
static SWEEPING: AtomicBool = AtomicBool::new(false);

fn pop_sweep() -> String {
    if SWEEPING.swap(true, Ordering::Relaxed) {
        SWEEPING.store(false, Ordering::Relaxed);
        return "Walk-through stopping".into();
    }
    let _ = std::thread::Builder::new().name("victory-trainer-sweep".into()).spawn(|| {
        for (row, (label, ..)) in POP_TEST.iter().enumerate() {
            if !SWEEPING.load(Ordering::Relaxed) {
                break;
            }
            if pop_test_at(row).is_none() {
                continue;
            }
            for hold in &POP_HOLD {
                hold.store(-1, Ordering::Relaxed);
            }
            POP_HOLD[row].store(0, Ordering::Relaxed);
            log(&format!("traffic walk-through: {label} held at 0"));
            for left in (1..=SWEEP_SECONDS).rev() {
                set_status(&format!("Testing {label} ({left} s): are the far-away cars gone?"));
                std::thread::sleep(std::time::Duration::from_secs(1));
                if !SWEEPING.load(Ordering::Relaxed) {
                    break;
                }
            }
        }
        for hold in &POP_HOLD {
            hold.store(-1, Ordering::Relaxed);
        }
        SWEEPING.store(false, Ordering::Relaxed);
        set_status("Walk-through done: all let go");
        log("traffic walk-through: done");
    });
    format!("Walk-through started: {SWEEP_SECONDS} s each, watch the far-away cars")
}

/// OdysseyVI 1.1.3B39: every frame: with No traffic, the population's this-frame traffic multipliers
/// at 0 (as the title's scripts ask for none, through its own commands); with No pedestrians, its people
/// multiplier at 0; and the test page's holds.
fn pop_frame(game: &Game) {
    let off = POP_OFF.load(Ordering::Relaxed);
    let put = |at: Option<usize>, bits: u32| {
        if let Some(at) = at {
            // SAFETY: a float of the title's data, found by the code that writes it (within the image).
            unsafe { (at as *mut u32).write_volatile(bits) };
        }
    };
    if off & POP_TRAFFIC != 0 {
        put(game.at(Site::TrafficFrame), 0);
        put(game.at(Site::OtherFrame), 0);
    }
    if off & POP_PEOPLE != 0 {
        put(game.at(Site::PopFrame), 0);
    }
    for (row, hold) in POP_HOLD.iter().enumerate() {
        let held = hold.load(Ordering::Relaxed);
        if held < 0 {
            continue;
        }
        if let Some((at, float)) = pop_test_at(row) {
            if float {
                put(Some(at), (held as f32).to_bits());
            } else {
                // SAFETY: a byte of the title's data, found by the code that writes it.
                unsafe { (at as *mut u8).write_volatile(held as u8) };
            }
        }
    }
}

/// The title's update step calls this in place of its cheat input function.
extern "win64" fn frame_hook() {
    let Some(game) = GAME.get() else { return };
    // SAFETY: the title's own function, called where the title called it, with what it takes: nothing.
    unsafe { (game.cheats_update)() };
    pop_frame(game);
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    if BROKEN.load(Ordering::Relaxed) || !work_waits(frame) {
        return;
    }
    let closure = Closure { data: TICKET.as_ptr().cast(), call: deferred, copy: copy_ticket, drop: drop_ticket };
    // SAFETY: the title's deferred call, as its cheat input function calls it for a typed cheat.
    unsafe { (game.defer)(CHEAT_QUEUE, &closure) };
}

unsafe extern "win64" fn deferred(_ticket: *mut u32) {
    let Some(game) = GAME.get() else { return };
    // SAFETY: this is the deferred call, on the title's thread.
    if catch_unwind(AssertUnwindSafe(|| unsafe { game.work() })).is_err() {
        BROKEN.store(true, Ordering::Relaxed);
        log("the trainer's work in the title failed once; nothing more is done there");
    }
}

unsafe extern "win64" fn copy_ticket(to: *mut u32, from: *const u32) {
    if !to.is_null() && !from.is_null() {
        // SAFETY: the queue's storage for one entry and our ticket: four bytes each.
        unsafe { to.write_unaligned(from.read_unaligned()) };
    }
}

unsafe extern "win64" fn drop_ticket(_ticket: *mut u32) {}

fn ask(request: Request) {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push_back(request);
}

// ---------------------------------------------------------------------------------------------------------
// Hotkeys.

fn foreground_is_ours() -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    // SAFETY: plain queries.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, &mut pid);
        pid == GetCurrentProcessId()
    }
}

fn down(key: u16) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    // SAFETY: a plain query.
    (unsafe { GetAsyncKeyState(i32::from(key)) } as u16 & 0x8000) != 0
}

fn hotkeys() {
    const CTRL: u16 = 0x11;
    const SHIFT: u16 = 0x10;
    const F5: u16 = 0x74;
    // OdysseyVI 1.1.3B39: and F10, the recorder's marker.
    let keys = [F5, F5 + 1, F5 + 2, F5 + 3, F5 + 4, F5 + 7, F5 + 6, F5 + 5]; // F5..F9, F12, F11, F10
    let mut was = [false; 8];
    let mut menu = Menu::default();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(40));
        menu.tick(foreground_is_ours());
        if !foreground_is_ours() || !down(CTRL) {
            was = [false; 8];
            continue;
        }
        let shift = down(SHIFT);
        for (i, &key) in keys.iter().enumerate() {
            let now = down(key);
            if now && !was[i] {
                let request = match (key - F5, shift) {
                    (0, _) => Request::Cheat(CHEAT_HEALTH),
                    (1, false) => Request::Wanted(0),
                    (1, true) => {
                        let on = !NEVER_WANTED.fetch_xor(true, Ordering::Relaxed);
                        log(&format!("never wanted {}", if on { "on" } else { "off" }));
                        was[i] = now;
                        continue;
                    }
                    (2, _) => Request::WantedUp,
                    (3, _) => {
                        let n = NEXT_VEHICLE.fetch_add(1, Ordering::Relaxed) % VEHICLE_CHEATS;
                        Request::Vehicle(CHEAT_VEHICLES + n)
                    }
                    (4, false) => Request::Cheat(CHEAT_WEATHER),
                    (4, true) => Request::WeatherFree,
                    (7, false) => Request::Hours(1),
                    (7, true) => Request::ClockPausedFlip,
                    (6, _) => Request::Calls,
                    (5, _) => {
                        record_mark();
                        was[i] = now;
                        continue;
                    }
                    _ => {
                        was[i] = now;
                        continue;
                    }
                };
                log(&format!("asked: {request:?}"));
                ask(request);
            }
            was[i] = now;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// The in-game menu (Num *, the numpad).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Main,
    Player,
    Vehicles,
    World,
    Money,
    MoneyFind,
    Hook,
    Experimental,
    /// OdysseyVI 1.1.3B39: every vehicle model in the game, by type number.
    AllVehicles,
    VehicleKind(u32),
    /// OdysseyVI 1.1.3B39: the population's switches and multipliers, to hold one by one (Experimental).
    PopTest,
    /// OdysseyVI 1.1.3B43: going places, and the saved spots.
    Teleport,
    Spots,
    /// OdysseyVI 1.1.3B43: the weapon switches.
    Weapons,
    /// OdysseyVI 1.1.3B43: the vehicle the player is in.
    ThisVehicle,
    /// OdysseyVI 1.1.3B43: every named vehicle by class (Super, Sports, Muscle…), and one class's.
    Classes,
    Class(usize),
    /// OdysseyVI 1.1.3B44: people: spawn or become (0 spawn, 1 become), by category; bodyguards.
    People,
    PeopleKinds(u8),
    PeopleIn(u8, usize),
    Bodyguards,
    /// OdysseyVI 1.1.3B44: the weapons to give, by group.
    WeaponGroups,
    WeaponGroup(usize),
    /// OdysseyVI 1.1.3B44: animations, by group.
    Animations,
    AnimGroup(usize),
    /// OdysseyVI 1.1.3B44: one category of saved spots ("Category|Name" in saved-spots.txt).
    SpotGroup(usize),
    /// OdysseyVI 1.1.3B46: multiplayer.
    Multiplayer,
    /// OdysseyVI 1.1.3B53: the named places: by region, a region's districts, a district's places, all of
    /// them (to search), the nearest.
    Places,
    PlaceRegion(u8),
    PlaceDistrict(u16),
    PlacesAll,
    PlacesNear,
    /// OdysseyVI 1.1.3B53: every vehicle in the game, A to Z (to search).
    EveryVehicle,
    /// OdysseyVI 1.1.3B53: the wardrobe: its page, clothing (0) or hair and body (1), one category, what's on,
    /// the saved outfits.
    Wardrobe,
    WardrobeGroup(u8),
    WardrobeCat(u8),
    Wearing,
    Outfits,
}

/// What a menu row does when picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Open(Page),
    Ask(Request),
    God,
    NeverWanted,
    /// Start typing a number for the money finder.
    Type(Typing),
    /// The money finder from the start again.
    MoneyReset,
    /// OdysseyVI 1.1.3B39: write `model-snapshot.txt`.
    Snapshot,
    /// OdysseyVI 1.1.3B41: the player's spot to `saved-spots.txt`.
    SaveSpot,
    /// OdysseyVI 1.1.3B41: the traffic test page's walk-through, started or stopped.
    PopSweep,
    /// OdysseyVI 1.1.3B39: the next hold for a population test row (not held, 0, 1).
    PopHold(usize),
    /// OdysseyVI 1.1.3B43: something done once inside the game's scripts.
    Script(script::Act),
    /// OdysseyVI 1.1.3B43: a switch held inside the game's scripts, on or off.
    Hold(script::Held),
    /// OdysseyVI 1.1.3B43: a choice's next option.
    Next(script::Choice),
    /// OdysseyVI 1.1.3B44: something that takes frames (making people, giving weapons...).
    Job(script::spawn::Job),
    /// OdysseyVI 1.1.3B44: a bodyguard setting's next option (0 kind, 1 weapons, 2 health).
    Guard(u8),
    /// OdysseyVI 1.1.3B44: animations on you or on the nearest person.
    AnimTarget,
    /// OdysseyVI 1.1.3B46: join the multiplayer room again.
    Reconnect,
    /// OdysseyVI 1.1.3B49: the room's shared time and weather, on or off.
    ShareWorld,
    StoryActors,
    TextureDetail,
    Foliage,
    /// OdysseyVI 1.1.3B49: names over the other players, on or off.
    ShowNames,
    /// OdysseyVI 1.1.3B55: share this player's map waypoint with everyone.
    ShareWaypoint,
    /// OdysseyVI 1.1.3B53: search this page (type to filter), or show it all again.
    Search,
    ClearSearch,
    /// OdysseyVI 1.1.3B53: the story statuses' next pins, and the crowd's switches.
    Relationship,
    Criminal,
    FreezeAll,
    Riot,
    RiotMe,
    /// OdysseyVI 1.1.3B51: the radar, the others' shots hurting, and spawns shared, on or off.
    ShowRadar,
    CanBeHurt,
    ShareSpawns,
    /// A row that only shows something.
    Nothing,
}

/// A page's rows: label, value at the right, and what picking it does.
fn rows(page: Page) -> Vec<(String, String, Pick)> {
    let on = |b: bool| if b { "On" } else { "Off" }.to_string();
    let go = |p: Page| ("›".to_string(), Pick::Open(p));
    let mut out: Vec<(String, String, Pick)> = Vec::new();
    let mut add = |label: &str, (value, pick): (String, Pick)| out.push((label.to_string(), value, pick));
    // OdysseyVI 1.1.3B43: the script features' rows.
    let hold = |h: script::Held| (on(script::held(h)), Pick::Hold(h));
    let next = |c: script::Choice| (script::choice_text(c), Pick::Next(c));
    let act = |a: script::Act| (String::new(), Pick::Script(a));
    match page {
        Page::Main => {
            add("Player", go(Page::Player));
            add("Teleport", go(Page::Teleport));
            add("Vehicles", go(Page::Vehicles));
            add("Weapons", go(Page::Weapons));
            add("People and bodyguards", go(Page::People));
            add("Multiplayer", go(Page::Multiplayer));
            add("Animations", go(Page::Animations));
            add("World", go(Page::World));
            add("Money", go(Page::Money));
            add("Script hook", go(Page::Hook));
            add("Experimental", go(Page::Experimental));
        }
        Page::Player => {
            let at = GAME.get().and_then(Game::position).map_or("—".to_string(), |(x, y, z)| format!("{x:.1}, {y:.1}, {z:.1}"));
            add("Position on the map (X, Y, Z)", (at, Pick::Nothing));
            add("God mode", (on(GOD.load(Ordering::Relaxed)), Pick::God));
            add("Heal now (health and stamina)", (String::new(), Pick::Ask(Request::Cheat(CHEAT_HEALTH))));
            add("Never wanted", (on(NEVER_WANTED.load(Ordering::Relaxed)), Pick::NeverWanted));
            add("Clear wanted level", (String::new(), Pick::Ask(Request::Wanted(0))));
            add("Wanted level +1", (String::new(), Pick::Ask(Request::WantedUp)));
            // OdysseyVI 1.1.3B43, from ViceMenu (ViceHook).
            add("Police ignore you", hold(script::Held::PoliceIgnore));
            add("Everyone ignores you", hold(script::Held::EveryoneIgnore));
            add("Never fall over (no ragdoll)", hold(script::Held::NoRagdoll));
            add("Invisible", hold(script::Held::Invisible));
            add("Unlimited stamina", hold(script::Held::Stamina));
            add("Run speed", next(script::Choice::Run));
            add("Super jump", hold(script::Held::SuperJump));
            add("Freeze in place", hold(script::Held::Freeze));
            add("Launch up", act(script::Act::LaunchUp));
            add("Bring the other character here", act(script::Act::BringOther));
            add("Show position and speed (menu closed)", hold(script::Held::ShowHud));
            add("Save this spot (saved-spots.txt)", (String::new(), Pick::SaveSpot));
            // OdysseyVI 1.1.3B53: from GHST Trainer (VIper's) and Kerosene.
            add("Relationship (Jason and Lucia)", (script::spawn::story::relationship().to_string(), Pick::Relationship));
            add("Criminal status", (script::spawn::story::criminal().to_string(), Pick::Criminal));
            add("Wardrobe (experimental)", go(Page::Wardrobe));
        }
        Page::Teleport => {
            add(&format!("Places ({})", locations::PLACES.len()), go(Page::Places));
            add("To the map waypoint", act(script::Act::Waypoint));
            add("Into the nearest vehicle", act(script::Act::NearestVehicle));
            add("To the other character", act(script::Act::ToOther));
            add("Forward 5 m", act(script::Act::Step(5, 0)));
            add("Up 5 m", act(script::Act::Step(0, 5)));
            add("Down 5 m", act(script::Act::Step(0, -5)));
            add("Fly through anything (W S, Space Ctrl, Shift)", hold(script::Held::NoClip));
            add("Free camera (hidden; back where you were after)", hold(script::Held::FreeCam));
            add("Save this spot (saved-spots.txt)", (String::new(), Pick::SaveSpot));
            add("Saved spots", go(Page::Spots));
        }
        Page::Spots => {
            let spots = script::spots();
            if spots.is_empty() {
                add("None saved yet: pick \"Save this spot\" somewhere", (String::new(), Pick::Nothing));
            }
            // 1.1.3B44: "Category|Name" spots under their category, the others as they are.
            for (n, group) in spot_groups(&spots).into_iter().enumerate() {
                let count = spots.iter().filter(|s| spot_group(&s.0) == Some(group.as_str())).count();
                add(&group, (format!("{count}  ›"), Pick::Open(Page::SpotGroup(n))));
            }
            for (n, (name, at)) in spots.into_iter().enumerate().take(usize::from(u16::MAX)) {
                if spot_group(&name).is_none() {
                    add(&name, (format!("{:.0}, {:.0}, {:.0}", at.x, at.y, at.z), Pick::Script(script::Act::GoSpot(n as u16))));
                }
            }
        }
        Page::SpotGroup(g) => {
            let spots = script::spots();
            let group = spot_groups(&spots).into_iter().nth(g).unwrap_or_default();
            let these: Vec<(usize, String, script::V3)> = spots
                .into_iter()
                .enumerate()
                .take(usize::from(u16::MAX))
                .filter(|(_, (name, _))| spot_group(name) == Some(group.as_str()))
                .map(|(n, (name, at))| (n, name.split_once('|').map_or(name.as_str(), |(_, rest)| rest).trim().to_string(), at))
                .collect();
            if these.is_empty() {
                add("None", (String::new(), Pick::Nothing));
            }
            for (n, shown, at) in these {
                add(&shown, (format!("{:.0}, {:.0}, {:.0}", at.x, at.y, at.z), Pick::Script(script::Act::GoSpot(n as u16))));
            }
        }
        Page::Weapons => {
            // 1.1.3B44 (Kerosene's): weapons given as inventory items, which the story characters keep.
            add("Give a weapon", go(Page::WeaponGroups));
            add("Give every weapon", (String::new(), Pick::Job(script::spawn::Job::GiveAll)));
            add("Fill my ammo", (String::new(), Pick::Job(script::spawn::Job::Refill)));
            add("Endless ammo (no reloading)", hold(script::Held::EndlessClip));
            add("Explosive bullets (what you aim at)", hold(script::Held::ExplosiveAim));
            add("One-shot kills (who you aim at)", hold(script::Held::OneShot));
        }
        Page::ThisVehicle => {
            add("Repair and clean", act(script::Act::Repair));
            add("Indestructible", hold(script::Held::VehicleGod));
            add("Keep it repaired", hold(script::Held::VehicleRepair));
            add("Engine power", next(script::Choice::Power));
            add("Speed boost", act(script::Act::Boost));
            add("Stop", act(script::Act::Stop));
            add("Jump", act(script::Act::Jump));
            add("Fix the tyres", act(script::Act::FixTyres));
            add("Flip upright", act(script::Act::Flip));
            add("Livery", act(script::Act::LiveryNext));
            add("Open all doors", act(script::Act::DoorsOpen));
            add("Shut all doors", act(script::Act::DoorsShut));
            add("Lock the doors", act(script::Act::Lock));
            add("Unlock the doors", act(script::Act::Unlock));
            add("Engine on", act(script::Act::EngineOn));
            add("Never fall off a bike", hold(script::Held::StayOn));
        }
        Page::Classes => {
            for (n, class) in vehicles::CLASSES.iter().enumerate() {
                let count = vehicles::VEHICLES.iter().filter(|v| v.3 == *class).count();
                add(*class, (format!("{count}  ›"), Pick::Open(Page::Class(n))));
            }
        }
        Page::Class(n) => {
            let class = vehicles::CLASSES.get(n).copied().unwrap_or("");
            let mut these: Vec<&(u64, &str, &str, &str)> = vehicles::VEHICLES.iter().filter(|v| v.3 == class).collect();
            these.sort_by_key(|v| v.2.trim_start_matches('\'').to_ascii_lowercase());
            if these.is_empty() {
                add("None", (String::new(), Pick::Nothing));
            }
            for v in these {
                add(v.2, ("Spawn".to_string(), Pick::Ask(Request::Model(v.0))));
            }
        }
        Page::WeaponGroups => {
            let groups = script::spawn::weapon_groups();
            if groups.is_empty() {
                add("Not read yet: load into the game first", (String::new(), Pick::Nothing));
            }
            for (n, (group, count)) in groups.into_iter().enumerate() {
                add(group, (format!("{count}  ›"), Pick::Open(Page::WeaponGroup(n))));
            }
        }
        Page::WeaponGroup(n) => {
            let group = script::spawn::weapon_groups().get(n).map_or("", |g| g.0);
            let these = script::spawn::weapons_in(group);
            if these.is_empty() {
                add("None", (String::new(), Pick::Nothing));
            }
            for (hash, name) in these {
                add(name, ("Give".to_string(), Pick::Job(script::spawn::Job::Give(hash))));
            }
        }
        Page::People => {
            let job = |j: script::spawn::Job| (String::new(), Pick::Job(j));
            add("Spawn a person", go(Page::PeopleKinds(0)));
            add("Become a person", go(Page::PeopleKinds(1)));
            add("Back to my character", job(script::spawn::Job::Restore));
            add("Become the nearest person (save first)", job(script::spawn::Job::BecomeNearest));
            add("Switch to the other character (save first)", job(script::spawn::Job::SwitchOther));
            add("Remove the people I spawned", job(script::spawn::Job::DeleteSpawned));
            add("Bodyguards", go(Page::Bodyguards));
        }
        Page::PeopleKinds(mode) => {
            for (n, kind) in people::CATEGORIES.iter().enumerate() {
                let count = people::PEOPLE.iter().filter(|p| p.2 == *kind).count();
                add(kind, (format!("{count}  ›"), Pick::Open(Page::PeopleIn(mode, n))));
            }
        }
        Page::PeopleIn(mode, kind) => {
            let kind = people::CATEGORIES.get(kind).copied().unwrap_or("");
            let mut these: Vec<(String, u16)> = people::PEOPLE
                .iter()
                .enumerate()
                .filter(|(_, p)| p.2 == kind)
                .map(|(n, p)| (script::spawn::pretty(p.1), n as u16))
                .collect();
            these.sort();
            if these.is_empty() {
                add("None", (String::new(), Pick::Nothing));
            }
            for (name, n) in these {
                let (value, job) = if mode == 0 {
                    ("Spawn", script::spawn::Job::Spawn(n))
                } else {
                    ("Become", script::spawn::Job::Become(n))
                };
                add(&name, (value.to_string(), Pick::Job(job)));
            }
        }
        Page::Places => {
            add("Search every place", go(Page::PlacesAll));
            add("Nearest to me", go(Page::PlacesNear));
            for (r, region) in locations::REGIONS.iter().enumerate() {
                let n = locations::PLACES.iter().filter(|p| usize::from(locations::DISTRICTS[usize::from(p.2)].0) == r).count();
                add(region, (format!("{n}  ›"), Pick::Open(Page::PlaceRegion(r as u8))));
            }
        }
        Page::PlaceRegion(r) => {
            for (d, (region, district)) in locations::DISTRICTS.iter().enumerate() {
                if *region == r {
                    let n = locations::PLACES.iter().filter(|p| usize::from(p.2) == d).count();
                    add(district, (format!("{n}  ›"), Pick::Open(Page::PlaceDistrict(d as u16))));
                }
            }
        }
        Page::PlaceDistrict(d) => {
            for (n, p) in locations::PLACES.iter().enumerate() {
                if p.2 == d {
                    add(p.0, (place_note(p), Pick::Script(script::Act::GoPlace(n as u16))));
                }
            }
        }
        Page::PlacesAll => {
            for (n, p) in locations::PLACES.iter().enumerate() {
                add(&format!("{}, {}", p.0, p.1), (place_note(p), Pick::Script(script::Act::GoPlace(n as u16))));
            }
        }
        Page::PlacesNear => match GAME.get().and_then(Game::position) {
            Some((x, y, _)) => {
                for (n, d) in nearest_places(x, y, 30) {
                    let p = &locations::PLACES[n];
                    add(&format!("{}, {}", p.0, p.1), (format!("{d:.0} m"), Pick::Script(script::Act::GoPlace(n as u16))));
                }
            }
            None => add("Where you are isn't readable yet", (String::new(), Pick::Nothing)),
        },
        Page::EveryVehicle => {
            let mut all: Vec<(bool, String, u64)> =
                all_vehicles().iter().map(|v| (vehicle_entry(v.hash).is_none(), vehicle_name(v.hash), v.hash)).collect();
            if all.is_empty() {
                // Not read from the game yet: the named ones.
                all = vehicles::VEHICLES.iter().map(|v| (false, v.2.to_string(), v.0)).collect();
            }
            all.sort_by(|a, b| (a.0, a.1.trim_start_matches('\'').to_ascii_lowercase()).cmp(&(b.0, b.1.trim_start_matches('\'').to_ascii_lowercase())));
            for (_, name, hash) in all {
                add(&name, ("Spawn".to_string(), Pick::Ask(Request::Model(hash))));
            }
        }
        Page::Wardrobe => {
            match script::spawn::story::wardrobe() {
                None => add("Reading the wardrobe…", (String::new(), Pick::Nothing)),
                Some(w) if !w.why.is_empty() => add("Not available", (w.why.clone(), Pick::Nothing)),
                Some(w) => {
                    let worn = w.pieces.iter().filter(|p| p.worn && script::spawn::story::item_info(p.item).is_some()).count();
                    add("Whose", (if w.jason { "Jason" } else { "Lucia" }.to_string(), Pick::Nothing));
                    add("Wearing now", (format!("{worn}  ›"), Pick::Open(Page::Wearing)));
                    add("Clothing", go(Page::WardrobeGroup(0)));
                    add("Hair and body", go(Page::WardrobeGroup(1)));
                    add("Outfits", go(Page::Outfits));
                    add("Take off everything", (String::new(), Pick::Job(script::spawn::Job::TakeOffAll)));
                }
            }
            add("Back to the story outfit", (String::new(), Pick::Job(script::spawn::Job::StoryOutfit)));
            add("Read the wardrobe again", (String::new(), Pick::Job(script::spawn::Job::WardrobeRead)));
            add("Each change makes your character again", (String::new(), Pick::Nothing));
        }
        Page::WardrobeGroup(g) => {
            let owned = wardrobe_owned();
            let mut any = false;
            for (c, (name, group)) in wardrobe::CATEGORIES.iter().enumerate() {
                let n = owned.iter().filter(|o| o.2 == c).count();
                if *group == g && n > 0 {
                    any = true;
                    add(name, (format!("{n}  ›"), Pick::Open(Page::WardrobeCat(c as u8))));
                }
            }
            if !any {
                add("Nothing owned here (or not read yet)", (String::new(), Pick::Nothing));
            }
        }
        Page::WardrobeCat(c) => {
            for (item, worn, cat, name) in wardrobe_owned() {
                if cat == usize::from(c) {
                    let value = if worn { "Wearing" } else { "Put on" };
                    add(&name, (value.to_string(), Pick::Job(script::spawn::Job::Wear(item, !worn))));
                }
            }
        }
        Page::Wearing => {
            for (item, _, cat, name) in wardrobe_owned().into_iter().filter(|o| o.1) {
                let group = wardrobe::CATEGORIES.get(cat).map_or("", |c| c.0);
                add(&name, (format!("{group}  Take off"), Pick::Job(script::spawn::Job::Wear(item, false))));
            }
        }
        Page::Outfits => {
            let jason = script::spawn::story::wardrobe().is_none_or(|w| w.jason);
            let saved = script::spawn::story::saved_outfits(jason);
            let first = if saved[0] { "Wear" } else { "Not saved" };
            add("The first look (kept with the first save)", (first.to_string(), Pick::Job(script::spawn::Job::WearOutfit(0))));
            for n in 1..=3u8 {
                let state = if saved[usize::from(n)] { "Wear" } else { "Empty" };
                add(&format!("Outfit {n}"), (state.to_string(), Pick::Job(script::spawn::Job::WearOutfit(n))));
            }
            for n in 1..=3u8 {
                add(&format!("Save what I'm wearing as outfit {n}"), (String::new(), Pick::Job(script::spawn::Job::SaveOutfit(n))));
            }
        }
        Page::Multiplayer => {
            let (status, name, server) = script::spawn::net::summary();
            add("Status", (status, Pick::Nothing));
            if !server.is_empty() {
                add("Server", (server, Pick::Nothing));
                add("Playing as", (name, Pick::Nothing));
            }
            add("Connect again", (String::new(), Pick::Reconnect));
            add("Names over players", (on(script::spawn::net::show_names()), Pick::ShowNames));
            add("Radar", (on(script::spawn::net::show_radar()), Pick::ShowRadar));
            add("Their shots can hurt me", (on(script::spawn::net::can_be_hurt()), Pick::CanBeHurt));
            add("Share what we spawn", (on(script::spawn::net::share_spawns()), Pick::ShareSpawns));
            // OdysseyVI 1.1.3B55: markers.
            add("Share my map waypoint", (String::new(), Pick::ShareWaypoint));
            match script::spawn::net::sync::last_waypoint() {
                Some(m) => add(&format!("Go to {}'s waypoint", m.name), act(script::Act::GoMarker)),
                None => add("No shared waypoint yet", (String::new(), Pick::Nothing)),
            }
            add("Ping where I point", ("Num /".to_string(), Pick::Nothing));
            add("Chat", ("Press T in the game".to_string(), Pick::Nothing));
            add("Share host story NPCs and vehicles", (on(script::spawn::net::world::story_actors()), Pick::StoryActors));
            add("Share time and weather", (on(script::spawn::net::share_world()), Pick::ShareWorld));
            add("Time and weather from", (script::spawn::net::world_host(), Pick::Nothing));
            let rates = script::spawn::net::rates();
            if let Some((sending, _)) = &rates {
                add("Sending", (format!("{sending:.0} a second"), Pick::Nothing));
            }
            let me = GAME.get().and_then(Game::position);
            let others = script::spawn::net::players();
            if others.is_empty() {
                add("No one else here yet", (String::new(), Pick::Nothing));
            }
            for (n, name, at) in others {
                let value = match (at, me) {
                    (Some(a), Some((x, y, z))) => {
                        format!("{:.0} m  Go to", ((a.x - x).powi(2) + (a.y - y).powi(2) + (a.z - z).powi(2)).sqrt())
                    }
                    _ => "…".to_string(),
                };
                let value = match rates.as_ref().and_then(|r| r.1.iter().find(|e| e.0 == n)) {
                    Some((_, per)) => format!("{per:.0}/s  {value}"),
                    None => value,
                };
                add(&name, (value, Pick::Script(script::Act::GoPlayer(n))));
            }
        }
        Page::Bodyguards => {
            add("Hire a bodyguard", (String::new(), Pick::Job(script::spawn::Job::Hire(1))));
            add("Hire three", (String::new(), Pick::Job(script::spawn::Job::Hire(3))));
            add("Kind", (script::spawn::guard_setting(0), Pick::Guard(0)));
            add("Their weapons", (script::spawn::guard_setting(1), Pick::Guard(1)));
            add("Their health", (script::spawn::guard_setting(2), Pick::Guard(2)));
            add("With you now", (script::spawn::guards().to_string(), Pick::Nothing));
            add("Dismiss them all", (String::new(), Pick::Job(script::spawn::Job::Dismiss)));
        }
        Page::Animations => {
            add("Play on", (script::spawn::anim_target().to_string(), Pick::AnimTarget));
            add("Stop the animation", (String::new(), Pick::Job(script::spawn::Job::StopAnimation)));
            for (n, group) in anims::GROUPS.iter().enumerate() {
                let count = anims::ANIMATIONS.iter().filter(|a| usize::from(a.1) == n).count();
                if count > 0 {
                    add(group, (format!("{count}  ›"), Pick::Open(Page::AnimGroup(n))));
                }
            }
        }
        Page::AnimGroup(g) => {
            let these: Vec<(usize, &str)> =
                anims::ANIMATIONS.iter().enumerate().filter(|(_, a)| usize::from(a.1) == g).map(|(n, a)| (n, a.2)).collect();
            if these.is_empty() {
                add("None", (String::new(), Pick::Nothing));
            }
            for (n, name) in these {
                add(name, ("Play".to_string(), Pick::Job(script::spawn::Job::Animate(n as u16))));
            }
        }
        Page::Vehicles => {
            // OdysseyVI 1.1.3B43: the vehicle the player is in, every named vehicle by class, and getting in.
            add("This vehicle", go(Page::ThisVehicle));
            add("Every vehicle by class (by name)", go(Page::Classes));
            add("Every vehicle, A to Z (search)", go(Page::EveryVehicle));
            add("Get in after spawning", hold(script::Held::GetInSpawned));
            // Of the title's nine vehicle cheats only the last one's model is in this build (the other eight's
            // aren't registered, so the title's own cheat can't make them either).
            add("Motorcycle", ("Spawn".to_string(), Pick::Ask(Request::Vehicle(CHEAT_VEHICLES + VEHICLE_CHEATS - 1))));
            // OdysseyVI 1.1.3B35: every model the trainer has seen the game make (traffic, parked cars,
            // missions), named from vehicle-names.txt where it has a name, kept in seen-vehicles.txt.
            // OdysseyVI 1.1.3B39: every vehicle model in the game, by type number (what each number is
            // isn't known yet: the snapshot is to tell).
            add("All vehicles in the game", go(Page::AllVehicles));
            add("Save a model snapshot (for working out names)", (String::new(), Pick::Snapshot));
            for model in seen_models() {
                add(&vehicle_name(model), ("Spawn".to_string(), Pick::Ask(Request::Model(model))));
            }
        }
        Page::AllVehicles => {
            let kinds = vehicle_kinds();
            if kinds.is_empty() {
                add("Not readable yet: load into the game first", (String::new(), Pick::Nothing));
            }
            for (kind, n) in kinds {
                add(&vehicle_kind_label(kind), (format!("{n}  ›"), Pick::Open(Page::VehicleKind(kind))));
            }
        }
        Page::VehicleKind(kind) => {
            let these: Vec<VehicleModel> = all_vehicles().into_iter().filter(|v| v.kind == kind).collect();
            if these.is_empty() {
                add("None found", (String::new(), Pick::Nothing));
            }
            // OdysseyVI 1.1.3B43: by name, the named ones first.
            let mut named: Vec<(bool, String, u64)> =
                these.iter().map(|v| (vehicle_entry(v.hash).is_none(), vehicle_name(v.hash), v.hash)).collect();
            named.sort_by(|a, b| (a.0, a.1.trim_start_matches('\'').to_ascii_lowercase()).cmp(&(b.0, b.1.trim_start_matches('\'').to_ascii_lowercase())));
            for (_, name, hash) in named {
                add(&name, ("Spawn".to_string(), Pick::Ask(Request::Model(hash))));
            }
        }
        Page::PopTest => {
            let sweeping = SWEEPING.load(Ordering::Relaxed);
            add(
                "Try each in turn (8 s each)",
                ((if sweeping { "Running: pick to stop" } else { "Start" }).to_string(), Pick::PopSweep),
            );
            for (i, (label, value)) in pop_test_rows().into_iter().enumerate() {
                add(&label, (value, Pick::PopHold(i)));
            }
        }
        Page::Money => {
            add("Cash now", (cash_shown(), Pick::Nothing));
            add("Set my cash to…", (String::new(), Pick::Type(Typing::Quick)));
            add("Find my cash (first time only)", go(Page::MoneyFind));
        }
        Page::MoneyFind => {
            let (places, busy) = money_state();
            add("1. Type your cash now, and search", (String::new(), Pick::Type(Typing::First)));
            add("2. Spend or earn some, type the new amount", (places.clone(), Pick::Type(Typing::Next)));
            add("3. Set my cash to…", (if busy { "…".to_string() } else { String::new() }, Pick::Type(Typing::Set)));
            add("Start over", (String::new(), Pick::MoneyReset));
        }
        Page::World => {
            add("Streamed texture detail", (graphics::texture_label().into(), Pick::TextureDetail));
            add("Foliage rendering", (graphics::foliage_label().into(), Pick::Foliage));
            // OdysseyVI 1.1.3B53: from Kerosene.
            add("Freeze everyone around (80 m)", (on(script::spawn::story::freeze_all()), Pick::FreezeAll));
            add("Riot (everyone within 60 m fights)", (on(script::spawn::story::riot()), Pick::Riot));
            add("The riot includes me", (on(script::spawn::story::riot_me()), Pick::RiotMe));
            add("Next weather", (String::new(), Pick::Ask(Request::Cheat(CHEAT_WEATHER))));
            add("Weather back to normal", (String::new(), Pick::Ask(Request::WeatherFree)));
            add("Time +1 hour", (String::new(), Pick::Ask(Request::Hours(1))));
            add("Freeze the clock", (on(CLOCK_STOPPED.load(Ordering::Relaxed)), Pick::Ask(Request::ClockPausedFlip)));
            // OdysseyVI 1.1.3B43, from ViceMenu (ViceHook).
            add("Time -1 hour", act(script::Act::HourBack));
            add("Morning (07:00)", act(script::Act::ClockTo(7)));
            add("Noon (12:00)", act(script::Act::ClockTo(12)));
            add("Evening (19:00)", act(script::Act::ClockTo(19)));
            add("Midnight (00:00)", act(script::Act::ClockTo(0)));
            add("Follow the PC's clock", hold(script::Held::PcClock));
            add("Game speed", next(script::Choice::Speed));
            add("Weather (pick for the next)", next(script::Choice::Weather));
            add("Keep this weather", hold(script::Held::KeepWeather));
            add("Rain", next(script::Choice::Rain));
            add("Wind", next(script::Choice::Wind));
            add("Traffic", next(script::Choice::Traffic));
            add("Pedestrians", next(script::Choice::People));
            add("No random police", hold(script::Held::NoPolice));
            add("No random trains", hold(script::Held::NoTrains));
            add("No random boats", hold(script::Held::NoBoats));
            add("Everyone runs away", hold(script::Held::EveryoneFlees));
            add("Gravity", next(script::Choice::Gravity));
            add("Clear the area (50 m)", act(script::Act::ClearArea));
            // OdysseyVI 1.1.3B45.
            add("Remove cars that appear far away", hold(script::Held::ClearFarCars));
        }
        Page::Hook => {
            let n = NATIVES.get().map_or(0, |m| m.len());
            add("Run call.txt", (format!("{n} commands found"), Pick::Ask(Request::Calls)));
            // OdysseyVI 1.1.3B43.
            add("Features in the game's scripts", (script::state_text().to_string(), Pick::Nothing));
        }
        Page::Experimental => {
            // (0 and 1 are the same code.)
            for n in [0, 3, 4] {
                add(&format!("Game cheat {n} (unknown: save first)"), ("Run".to_string(), Pick::Ask(Request::Cheat(n))));
            }
            add("Traffic test switches (distant cars)", go(Page::PopTest));
            // OdysseyVI 1.1.3B45: are the far-away cars real cars? (counts, and each in the log)
            add("Count the cars around me (to 400 m)", (String::new(), Pick::Job(script::spawn::Job::FindFarCars)));
        }
    }
    with_search(page, out)
}

/// OdysseyVI 1.1.3B44: a saved spot's category, for one named "Category|Name".
fn spot_group(name: &str) -> Option<&str> {
    name.split_once('|').map(|(group, _)| group.trim()).filter(|g| !g.is_empty())
}

/// The saved spots' categories, in the order they first come.
fn spot_groups(spots: &[(String, script::V3)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (name, _) in spots {
        if let Some(g) = spot_group(name)
            && !out.iter().any(|o| o == g)
        {
            out.push(g.to_string());
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------
// OdysseyVI 1.1.3B53: search on long pages, named places, the wardrobe's rows.

/// The page being searched and what's typed (or kept) for it.
static SEARCH: Mutex<Option<(Page, String)>> = Mutex::new(None);

/// Pages long enough to search.
fn searchable(page: Page) -> bool {
    matches!(
        page,
        Page::Class(_)
            | Page::VehicleKind(_)
            | Page::EveryVehicle
            | Page::PeopleIn(..)
            | Page::WeaponGroup(_)
            | Page::AnimGroup(_)
            | Page::Spots
            | Page::SpotGroup(_)
            | Page::PlaceDistrict(_)
            | Page::PlacesAll
            | Page::WardrobeCat(_)
    )
}

/// The search for `page`, if it's the one being searched.
fn search_for(page: Page) -> Option<String> {
    SEARCH.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|s| s.0 == page).map(|s| s.1.clone())
}

/// Whether a row's label matches a search: every word of it, in any order, any case.
pub(crate) fn matches_search(label: &str, search: &str) -> bool {
    let label = label.to_lowercase();
    search.split_whitespace().all(|w| label.contains(&w.to_lowercase()))
}

/// A searchable page's rows: "Search…" first, then the rows that match what's typed (all of them when nothing
/// is).
fn with_search(page: Page, rows: Vec<(String, String, Pick)>) -> Vec<(String, String, Pick)> {
    if !searchable(page) {
        return rows;
    }
    let search = search_for(page).filter(|s| !s.trim().is_empty());
    let mut out = Vec::with_capacity(rows.len() + 2);
    match &search {
        Some(s) => {
            let found: Vec<(String, String, Pick)> = rows.into_iter().filter(|r| matches_search(&r.0, s)).collect();
            out.push((format!("Search: {s}"), format!("{} found", found.len()), Pick::Search));
            out.push(("Show them all".to_string(), String::new(), Pick::ClearSearch));
            out.extend(found);
        }
        None => {
            out.push(("Search… (type, then Enter)".to_string(), format!("{}", rows.len()), Pick::Search));
            out.extend(rows);
        }
    }
    out
}

/// A place's note in the menu: its kind, and when it's in doubt (closed, demolished...).
fn place_note(p: &(&str, &str, u16, u8, f32, f32, f32, u8)) -> String {
    let kind = locations::CATEGORIES.get(usize::from(p.3)).copied().unwrap_or("");
    let flags: Vec<&str> =
        locations::FLAG_NAMES.iter().enumerate().filter(|(n, _)| *n > 0 && p.7 & (1 << n) != 0).map(|(_, f)| *f).collect();
    if flags.is_empty() { kind.to_string() } else { format!("{kind} ({})", flags.join(", ")) }
}

/// The places nearest to (x, y): their numbers and how far, nearest first.
pub(crate) fn nearest_places(x: f32, y: f32, n: usize) -> Vec<(usize, f32)> {
    let mut all: Vec<(usize, f32)> =
        locations::PLACES.iter().enumerate().map(|(i, p)| (i, ((p.4 - x).powi(2) + (p.5 - y).powi(2)).sqrt())).collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all.truncate(n);
    all
}

/// The wardrobe's pieces as last read that the catalog names: item, worn, category, name; by name.
fn wardrobe_owned() -> Vec<(u32, bool, usize, String)> {
    let Some(w) = script::spawn::story::wardrobe() else { return Vec::new() };
    let mut out: Vec<(u32, bool, usize, String)> = w
        .pieces
        .iter()
        .filter_map(|p| script::spawn::story::item_info(p.item).map(|(name, cat)| (p.item, p.worn, cat, name)))
        .collect();
    out.sort_by(|a, b| a.3.to_lowercase().cmp(&b.3.to_lowercase()));
    out
}

/// OdysseyVI 1.1.3B55: god mode, for the multiplayer room.
pub(crate) fn god_on() -> bool {
    GOD.load(Ordering::Relaxed)
}

fn title(page: Page) -> String {
    match page {
        Page::Main => "Txcizware".into(),
        Page::Player => "Player".into(),
        Page::Vehicles => "Vehicles".into(),
        Page::World => "World".into(),
        Page::Money => "Money".into(),
        Page::MoneyFind => "Find my cash".into(),
        Page::Hook => "Script hook".into(),
        Page::Experimental => "Experimental".into(),
        Page::AllVehicles => "All vehicles".into(),
        Page::VehicleKind(kind) => vehicle_kind_name(kind).map_or_else(|| format!("Vehicles of type {kind}"), str::to_string),
        Page::PopTest => "Traffic test switches".into(),
        Page::Teleport => "Teleport".into(),
        Page::Spots => "Saved spots".into(),
        Page::Weapons => "Weapons".into(),
        Page::ThisVehicle => "This vehicle".into(),
        Page::Classes => "Vehicles by class".into(),
        Page::Class(n) => vehicles::CLASSES.get(n).copied().unwrap_or("Vehicles").into(),
        Page::People => "People".into(),
        Page::Multiplayer => "Multiplayer".into(),
        Page::PeopleKinds(0) => "Spawn a person".into(),
        Page::PeopleKinds(_) => "Become a person".into(),
        Page::PeopleIn(_, n) => people::CATEGORIES.get(n).copied().unwrap_or("People").into(),
        Page::Bodyguards => "Bodyguards".into(),
        Page::WeaponGroups => "Give a weapon".into(),
        Page::WeaponGroup(n) => script::spawn::weapon_groups().get(n).map_or("Weapons", |g| g.0).into(),
        Page::Animations => "Animations".into(),
        Page::AnimGroup(n) => anims::GROUPS.get(n).copied().unwrap_or("Animations").into(),
        Page::SpotGroup(n) => spot_groups(&script::spots()).into_iter().nth(n).unwrap_or_else(|| "Saved spots".into()),
        Page::Places => "Places".into(),
        Page::PlaceRegion(r) => locations::REGIONS.get(usize::from(r)).copied().unwrap_or("Places").into(),
        Page::PlaceDistrict(d) => locations::DISTRICTS.get(usize::from(d)).map_or("Places", |d| d.1).into(),
        Page::PlacesAll => "Every place".into(),
        Page::PlacesNear => "Nearest places".into(),
        Page::EveryVehicle => "Every vehicle".into(),
        Page::Wardrobe => "Wardrobe".into(),
        Page::WardrobeGroup(0) => "Clothing".into(),
        Page::WardrobeGroup(_) => "Hair and body".into(),
        Page::WardrobeCat(c) => wardrobe::CATEGORIES.get(usize::from(c)).map_or("Wardrobe", |c| c.0).into(),
        Page::Wearing => "Wearing now".into(),
        Page::Outfits => "Outfits".into(),
    }
}

const MENU_HINT: &str = "Num 8/2 move  ·  Num 5 pick  ·  Num 0 back  ·  Num * close  ·  Pad: RB + left";
/// OdysseyVI 1.1.3B53: while typing a search (the keyboard is the search's until Enter or Esc).
const SEARCH_HINT: &str = "Type to search  ·  Enter keeps it  ·  Esc clears it";
const TYPING_HINT: &str = "Type with Num 0-9  ·  Num + done  ·  Num - delete  ·  Num . cancel";

/// The menu's state, kept on the hotkey thread.
#[derive(Default)]
struct Menu {
    open: bool,
    /// Pages back to the main one, each with its selected row; the last is shown.
    stack: Vec<(Page, usize)>,
    /// Keys down at the last look: Num *, 8, 2, 5, 6, 4, 0.
    was: [bool; 7],
    /// When the held up/down key last moved the selection, in looks (40 ms each).
    held_for: u32,
    /// A number being typed for the money finder, and what it's for.
    typing: Option<(Typing, String)>,
    /// Typing keys down at the last look: Num 0-9, +, -, . .
    typing_was: [bool; 13],
    /// OdysseyVI 1.1.3B44: the position card is up (menu closed), and the last position read for the speed.
    hud_shown: bool,
    hud_last: Option<(std::time::Instant, (f32, f32, f32))>,
    hud_speed: f32,
    /// OdysseyVI 1.1.3B53: the controller's buttons at the last look, and how long up or down is held.
    pad_was: u32,
    pad_held: u32,
    /// OdysseyVI 1.1.3B55: Num / (a multiplayer ping) down at the last look.
    ping_was: bool,
}

impl Menu {
    fn page(&self) -> (Page, usize) {
        self.stack.last().copied().unwrap_or((Page::Main, 0))
    }

    fn view(&self) -> victory_core::menu::View {
        let (page, selected) = self.page();
        let rows = rows(page);
        let searching = victory_core::menu::search_is_typing();
        let (status, hint) = match &self.typing {
            Some((what, digits)) => (format!("{}: {digits}_", what.prompt()), TYPING_HINT.to_string()),
            None if searching => (format!("Search: {}_", search_for(page).unwrap_or_default()), SEARCH_HINT.to_string()),
            None => (STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone(), MENU_HINT.to_string()),
        };
        // The selection kept on the page when a search makes it shorter.
        let selected = selected.min(rows.len().saturating_sub(1));
        victory_core::menu::View {
            title: title(page).to_string(),
            rows: rows.into_iter().map(|(label, value, _)| victory_core::menu::Row { label, value }).collect(),
            selected,
            status,
            hint,
        }
    }

    fn pick(&mut self) {
        let (page, selected) = self.page();
        let Some((label, _, pick)) = rows(page).into_iter().nth(selected) else { return };
        match pick {
            Pick::Open(to) => {
                // OdysseyVI 1.1.3B53: the wardrobe is read each time its page opens.
                if to == Page::Wardrobe {
                    script::spawn::post(script::spawn::Job::WardrobeRead);
                }
                self.stack.push((to, 0));
            }
            Pick::Search => {
                let start = search_for(page).unwrap_or_default();
                *SEARCH.lock().unwrap_or_else(|e| e.into_inner()) = Some((page, start.clone()));
                victory_core::menu::search_open(&start);
                if let Some(top) = self.stack.last_mut() {
                    top.1 = 0;
                }
            }
            Pick::ClearSearch => {
                *SEARCH.lock().unwrap_or_else(|e| e.into_inner()) = None;
                if let Some(top) = self.stack.last_mut() {
                    top.1 = 0;
                }
            }
            Pick::ShareWaypoint => {
                script::spawn::net::sync::ask_share_waypoint();
                set_status("Sharing your waypoint…");
            }
            Pick::Relationship => {
                let now = script::spawn::story::next_relationship();
                set_status(&format!("Relationship: {now}"));
            }
            Pick::Criminal => {
                let now = script::spawn::story::next_criminal();
                set_status(&format!("Criminal status: {now}"));
            }
            Pick::FreezeAll => {
                let now = script::spawn::story::flip_freeze_all();
                set_status(&format!("Freeze everyone around: {}", if now { "On" } else { "Off" }));
            }
            Pick::Riot => {
                let now = script::spawn::story::flip_riot();
                set_status(&format!("Riot: {}", if now { "On" } else { "Off" }));
            }
            Pick::RiotMe => {
                let now = script::spawn::story::flip_riot_me();
                set_status(&format!("The riot includes me: {}", if now { "On" } else { "Off" }));
            }
            Pick::Ask(request) => {
                log(&format!("menu: {label}: {request:?}"));
                set_status(&format!("{label}…"));
                ask(request);
            }
            Pick::God => {
                let on = !GOD.fetch_xor(true, Ordering::Relaxed);
                log(&format!("god mode {}", if on { "on" } else { "off" }));
                set_status(&format!("God mode {}", if on { "on" } else { "off" }));
            }
            Pick::Nothing => {}
            Pick::Type(what) => {
                self.typing = Some((what, String::new()));
            }
            Pick::MoneyReset => {
                money_reset();
                set_status("Money finder cleared: start at step 1");
            }
            Pick::NeverWanted => {
                let on = !NEVER_WANTED.fetch_xor(true, Ordering::Relaxed);
                log(&format!("never wanted {}", if on { "on" } else { "off" }));
                set_status(&format!("Never wanted {}", if on { "on" } else { "off" }));
            }
            Pick::PopSweep => {
                let now = pop_sweep();
                set_status(&now);
            }
            Pick::SaveSpot => match save_spot() {
                Ok(done) | Err(done) => set_status(&done),
            },
            Pick::Snapshot => match model_snapshot() {
                Ok(done) => set_status(&done),
                Err(why) => set_status(&why),
            },
            Pick::PopHold(row) => {
                let now = pop_test_next(row);
                log(&format!("traffic test: {label}: {now}"));
                set_status(&format!("{label}: {now}"));
            }
            Pick::Script(act) => {
                log(&format!("menu: {label}: {act:?}"));
                let said = script::ask(act);
                set_status(&format!("{label}: {said}"));
            }
            Pick::Hold(h) => {
                let on = script::flip(h);
                let note = if script::state_text() == "Running" { "" } else { " (works once you're in the game)" };
                set_status(&format!("{label} {}{note}", if on { "on" } else { "off" }));
            }
            Pick::Next(c) => {
                let now = script::next(c);
                set_status(&format!("{label}: {now}"));
            }
            Pick::Job(job) => {
                log(&format!("menu: {label}: {job:?}"));
                let said = script::spawn::post(job);
                set_status(&format!("{label}: {said}"));
            }
            Pick::Guard(which) => {
                let now = script::spawn::next_guard_setting(which);
                set_status(&format!("{label}: {now}"));
            }
            Pick::Reconnect => {
                let now = script::spawn::net::reconnect();
                set_status(&now);
            }
            Pick::ShowRadar => {
                let now = script::spawn::net::flip_show_radar();
                set_status(&format!("Radar: {}", if now { "On" } else { "Off" }));
            }
            Pick::CanBeHurt => {
                let now = script::spawn::net::flip_can_be_hurt();
                set_status(&format!("Their shots can hurt me: {}", if now { "On" } else { "Off" }));
            }
            Pick::ShareSpawns => {
                let now = script::spawn::net::flip_share_spawns();
                set_status(&format!("Share what we spawn: {}", if now { "On" } else { "Off" }));
            }
            Pick::ShowNames => {
                let now = script::spawn::net::flip_show_names();
                set_status(&format!("Names over players: {}", if now { "On" } else { "Off" }));
            }
            Pick::TextureDetail => { graphics::cycle_texture(); }
            Pick::Foliage => { graphics::cycle_foliage(); }
            Pick::StoryActors => {
                let enabled = script::spawn::net::world::toggle_story_actors();
                set_status(if enabled { "Story actor sharing on (host publishes)" } else { "Story actor sharing off" });
            }
            Pick::ShareWorld => {
                let now = script::spawn::net::flip_share_world();
                set_status(&format!("Share time and weather: {}", if now { "On" } else { "Off" }));
            }
            Pick::AnimTarget => {
                let now = script::spawn::next_anim_target();
                set_status(&format!("Animations play on: {now}"));
            }
        }
    }

    fn back(&mut self) {
        // OdysseyVI 1.1.3B53: leaving a searched page drops its search.
        let (page, _) = self.page();
        let mut search = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
        if search.as_ref().is_some_and(|s| s.0 == page) {
            *search = None;
        }
        drop(search);
        if self.stack.len() > 1 {
            self.stack.pop();
        } else {
            self.close();
        }
    }

    /// OdysseyVI 1.1.3B53: the menu on a controller (GHST Trainer's buttons): RB + d-pad left opens or closes it;
    /// d-pad up and down move (held, they repeat), A or d-pad right picks, B or d-pad left goes back. While it's
    /// open those buttons are the menu's, not the game's.
    fn pad(&mut self, front: bool) {
        use victory_core::menu::pad_button as pb;
        let now = if front { victory_core::menu::pad() } else { 0 };
        let was = self.pad_was;
        let pressed = |bit: u32| now & bit != 0 && was & bit == 0;
        if pressed(pb::LEFT) && now & pb::RIGHT_SHOULDER != 0 {
            if self.open {
                self.close();
            } else {
                self.open = true;
                self.stack = vec![(Page::Main, 0)];
            }
        } else if self.open && !victory_core::menu::search_is_typing() {
            if pressed(pb::UP) || pressed(pb::DOWN) {
                self.pad_held = 0;
                self.step(if pressed(pb::UP) { -1 } else { 1 });
            } else if now & (pb::UP | pb::DOWN) != 0 {
                self.pad_held += 1;
                if self.pad_held >= 10 && self.pad_held % 3 == 1 {
                    self.step(if now & pb::UP != 0 { -1 } else { 1 });
                }
            }
            if pressed(pb::A) || pressed(pb::RIGHT) {
                self.pick();
            } else if pressed(pb::B) || pressed(pb::LEFT) {
                self.back();
            }
        }
        self.pad_was = now;
        victory_core::menu::set_pad_owned(self.open && front);
    }

    fn close(&mut self) {
        self.open = false;
        self.typing = None;
        self.stack.clear();
        victory_core::menu::hide();
    }

    fn step(&mut self, by: isize) {
        let (page, selected) = self.page();
        let n = rows(page).len().max(1) as isize;
        let to = (selected as isize + by).rem_euclid(n) as usize;
        if let Some(top) = self.stack.last_mut() {
            top.1 = to;
        }
    }

    /// One look at the keys (every 40 ms); `front`: the game is in front.
    fn tick(&mut self, front: bool) {
        // OdysseyVI 1.1.3B53: the search being typed filters its page as it's typed; Enter keeps it, Esc drops it.
        if let Some(state) = victory_core::menu::search_poll() {
            let mut search = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
            match state {
                victory_core::menu::Search::Typing(text) => {
                    if let Some(s) = search.as_mut() {
                        if s.1 != text {
                            s.1 = text;
                            if let Some(top) = self.stack.last_mut() {
                                top.1 = 0;
                            }
                        }
                    }
                }
                victory_core::menu::Search::Done(text) => {
                    if text.is_empty() {
                        *search = None;
                    } else if let Some(s) = search.as_mut() {
                        s.1 = text;
                    }
                    // On the first match (below the search rows).
                    if let Some(top) = self.stack.last_mut() {
                        top.1 = if search.is_some() { 2 } else { 1 };
                    }
                }
                victory_core::menu::Search::Cancelled => *search = None,
            }
        }
        if victory_core::menu::search_is_typing() {
            // The keyboard is the search's (the overlay takes it); Num * still closes the menu.
            if !self.open {
                victory_core::menu::search_cancel();
            } else {
                victory_core::menu::show(self.view());
            }
        }
        self.pad(front);
        // OdysseyVI 1.1.3B55: Num / pings where the player points (multiplayer), when not typing.
        let ping = front && down(0x6F) && !victory_core::menu::search_is_typing() && !victory_core::chat::is_typing();
        if ping && !self.ping_was {
            script::spawn::net::sync::ask_ping();
        }
        self.ping_was = ping;
        const STAR: u16 = 0x6A;
        const NUM: [u16; 6] = [0x68, 0x62, 0x65, 0x66, 0x64, 0x60]; // 8, 2, 5, 6, 4, 0
        let now = [
            front && down(STAR),
            front && down(NUM[0]),
            front && down(NUM[1]),
            front && down(NUM[2]),
            front && down(NUM[3]),
            front && down(NUM[4]),
            front && down(NUM[5]),
        ];
        let was = self.was;
        let pressed = |i: usize| now[i] && !was[i];
        if pressed(0) {
            if self.open {
                self.close();
            } else {
                self.open = true;
                self.stack = vec![(Page::Main, 0)];
            }
        }
        if self.open && self.typing.is_some() {
            // Typing: Num 0-9 digits, + done, - delete, . cancel.
            let keys: [u16; 13] = [0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6B, 0x6D, 0x6E];
            let t_now: [bool; 13] = std::array::from_fn(|i| front && down(keys[i]));
            let t_was = self.typing_was;
            let hit = |i: usize| t_now[i] && !t_was[i];
            let mut done: Option<Result<(Typing, String), ()>> = None;
            if let Some((what, digits)) = self.typing.as_mut() {
                for d in 0..10 {
                    if hit(d) && digits.len() < 10 {
                        digits.push(char::from(b'0' + d as u8));
                    }
                }
                if hit(11) {
                    digits.pop();
                }
                if hit(12) {
                    done = Some(Err(()));
                } else if hit(10) {
                    done = Some(Ok((*what, digits.clone())));
                }
            }
            match done {
                Some(Err(())) => {
                    self.typing = None;
                    set_status("Typing cancelled");
                }
                Some(Ok((what, digits))) => {
                    self.typing = None;
                    match digits.parse::<i64>() {
                        Ok(v) if v <= i64::from(i32::MAX) => money_typed(what, v as i32),
                        _ => set_status("Type a whole number of dollars first"),
                    }
                }
                None => {}
            }
            self.typing_was = t_now;
            // While typing the numpad is the number only.
            self.was = now;
            victory_core::menu::show(self.view());
            return;
        }
        self.typing_was = [false; 13];
        if self.open {
            if pressed(1) || pressed(2) {
                self.held_for = 0;
                self.step(if pressed(1) { -1 } else { 1 });
            } else if now[1] || now[2] {
                // Held: moves again after about 0.4 s, then every 0.12 s.
                self.held_for += 1;
                if self.held_for >= 10 && self.held_for % 3 == 1 {
                    self.step(if now[1] { -1 } else { 1 });
                }
            }
            if pressed(3) || pressed(4) {
                self.pick();
            }
            if pressed(5) || pressed(6) {
                self.back();
            }
            if self.open {
                victory_core::menu::show(self.view());
            }
        }
        self.was = now;
        if !self.open {
            self.hud();
        }
    }

    /// OdysseyVI 1.1.3B44: with "Show position and speed" on and the menu closed, the menu's card shows the
    /// player's position on the map and their speed (from how far they went since the last look).
    fn hud(&mut self) {
        if !script::held(script::Held::ShowHud) {
            if self.hud_shown {
                self.hud_shown = false;
                self.hud_last = None;
                victory_core::menu::hide();
            }
            return;
        }
        let at = GAME.get().and_then(Game::position);
        let now = std::time::Instant::now();
        if let Some(p) = at {
            match self.hud_last {
                Some((then, q)) if now.duration_since(then) >= std::time::Duration::from_millis(250) => {
                    let metres = ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) + (p.2 - q.2).powi(2)).sqrt();
                    let speed = metres / now.duration_since(then).as_secs_f32();
                    // A teleport isn't speed.
                    self.hud_speed = if speed.is_finite() && speed < 300.0 { speed } else { 0.0 };
                    self.hud_last = Some((now, p));
                }
                None => self.hud_last = Some((now, p)),
                _ => {}
            }
        }
        let status = match at {
            Some((x, y, z)) => format!("X {x:.1}   Y {y:.1}   Z {z:.1}   {:.0} km/h", self.hud_speed * 3.6),
            None => "Position not readable yet".to_string(),
        };
        victory_core::menu::show(victory_core::menu::View {
            title: "Position and speed".into(),
            rows: Vec::new(),
            selected: 0,
            status,
            hint: String::new(),
        });
        self.hud_shown = true;
    }
}

// ---------------------------------------------------------------------------------------------------------
// The money finder: the in-game form of a memory search. The cash the player types is looked for as a
// 32-bit number in the title's writable memory, the places narrowed by the next amount typed, and once few
// are left the amount wanted is written to them all. What was found is logged (each place, and whether it
// is in the executable's data, in the player's character or elsewhere) so a later version can go straight
// there.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typing {
    First,
    Next,
    Set,
    /// "Set my cash" (through the remembered paths).
    Quick,
}

impl Typing {
    fn prompt(self) -> &'static str {
        match self {
            Typing::First => "Your cash now",
            Typing::Next => "Your cash now (after spending or earning)",
            Typing::Set | Typing::Quick => "Set cash to",
        }
    }
}

/// Places still matching, and whether a search is running.
static MONEY: Mutex<(Vec<usize>, bool)> = Mutex::new((Vec::new(), false));
/// The amount the places held at the last search (only places still holding it are written).
static MONEY_LAST: AtomicI32 = AtomicI32::new(0);
/// The most places a search keeps (a common number can be in millions of places).
const MONEY_MOST: usize = 20_000_000;
/// The most places the amount is written to.
const MONEY_WRITE_MOST: usize = 64;

fn money_state() -> (String, bool) {
    let m = MONEY.lock().unwrap_or_else(|e| e.into_inner());
    let places = if m.0.is_empty() { String::new() } else { format!("{} places", m.0.len()) };
    (places, m.1)
}

fn money_reset() {
    let mut m = MONEY.lock().unwrap_or_else(|e| e.into_inner());
    if !m.1 {
        m.0 = Vec::new();
    }
}

fn money_typed(what: Typing, value: i32) {
    if what == Typing::Quick {
        cash_set(value);
        return;
    }
    {
        let m = MONEY.lock().unwrap_or_else(|e| e.into_inner());
        if m.1 {
            set_status("A search is still running");
            return;
        }
        if what != Typing::First && m.0.is_empty() {
            set_status("Do step 1 first");
            return;
        }
        if what == Typing::Set && m.0.len() > MONEY_WRITE_MOST {
            set_status(&format!("Still {} places: spend or earn some more and do step 2 again", m.0.len()));
            return;
        }
    }
    match what {
        Typing::Set | Typing::Quick => money_write(value),
        Typing::First | Typing::Next => {
            MONEY.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
            set_status(&format!("Searching for ${value}…"));
            let first = what == Typing::First;
            let _ = std::thread::Builder::new().name("victory-trainer-money".into()).spawn(move || {
                let found = if first { money_search(value) } else { money_narrow(value) };
                MONEY_LAST.store(value, Ordering::Relaxed);
                let n = found.len();
                log(&format!("money finder: ${value}: {n} places"));
                {
                    let mut m = MONEY.lock().unwrap_or_else(|e| e.into_inner());
                    *m = (found, false);
                }
                set_status(&match n {
                    0 => "No place holds that amount: check it and start over".to_string(),
                    1..=MONEY_WRITE_MOST => format!("{n} places left: step 3 can set your cash"),
                    _ => format!("{n} places: spend or earn some, then step 2"),
                });
            });
        }
    }
}

/// The committed, readable and writable regions of the process (base, size), less guard pages, no-access,
/// uncached and write-combined memory (the graphics card's upload memory: very slow to read, and never where
/// the title keeps its numbers).
fn writable_regions() -> Vec<(usize, usize)> {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    const MEM_COMMIT: u32 = 0x1000;
    const WRITABLE: u32 = 0x04 | 0x08 | 0x40 | 0x80; // read-write, write-copy, and their executable kinds
    const GUARD_OR_NOACCESS: u32 = 0x100 | 0x01 | 0x200 | 0x400;
    let mut out = Vec::new();
    let mut at = 0x10000usize;
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: a query of our own address space into a struct of the right size.
        let got = unsafe { VirtualQuery(at as *const _, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) };
        if got == 0 {
            break;
        }
        let (base, size) = (info.BaseAddress as usize, info.RegionSize);
        if info.State == MEM_COMMIT && info.Protect & WRITABLE != 0 && info.Protect & GUARD_OR_NOACCESS == 0 {
            out.push((base, size));
        }
        match base.checked_add(size) {
            Some(next) if next > at => at = next,
            _ => break,
        }
    }
    out
}

/// Reads `regions` a piece at a time (pieces 8-byte aligned when the regions are), giving each piece's
/// address and bytes; stops when `f` says so.
fn each_piece(regions: &[(usize, usize)], buf: &mut [u8], mut f: impl FnMut(usize, &[u8]) -> bool) {
    for &(base, size) in regions {
        let mut off = 0;
        while off < size {
            let n = (size - off).min(buf.len());
            if read_bytes(base + off, &mut buf[..n]) && !f(base + off, &buf[..n]) {
                return;
            }
            off += n;
        }
    }
}

/// Every place in the process's writable memory holding `value` (4-byte aligned).
fn money_search(value: i32) -> Vec<usize> {
    let want = value.to_le_bytes();
    let mut out = Vec::new();
    let mut buf = vec![0u8; 4 << 20];
    each_piece(&writable_regions(), &mut buf, |at, bytes| {
        for (i, w) in bytes.chunks_exact(4).enumerate() {
            if w == want {
                out.push(at + i * 4);
            }
        }
        out.len() < MONEY_MOST
    });
    out
}

/// The places found so far that hold `value` now.
fn money_narrow(value: i32) -> Vec<usize> {
    let places = std::mem::take(&mut MONEY.lock().unwrap_or_else(|e| e.into_inner()).0);
    places.into_iter().filter(|&p| read_u32(p) == Some(value as u32)).collect()
}

/// Writes `value` to the places left that still hold the amount last searched for (a place that has
/// changed since is something else: it's left alone), logs where they are, and three seconds later logs
/// which kept the new amount and which the game put back: the one it puts back from is the real one,
/// kept somewhere the search can't see.
fn money_write(value: i32) {
    let places = MONEY.lock().unwrap_or_else(|e| e.into_inner()).0.clone();
    let last = MONEY_LAST.load(Ordering::Relaxed);
    let game = GAME.get();
    let ped = game.and_then(Game::ped);
    let mut written = 0;
    let mut wrote = Vec::new();
    for &p in &places {
        let old = read_u32(p).map_or(-1, |v| v as i32);
        if old != last {
            log(&format!("money finder: {p:#x}: now {old}, not the ${last} searched for: left alone"));
            continue;
        }
        let ok = write_bytes(p, &value.to_le_bytes());
        if ok {
            wrote.push(p);
        }
        written += usize::from(ok);
        let at = match (game, ped) {
            (Some(g), _) if (g.base..g.base + g.size).contains(&p) => format!("in the executable at +{:#x}", p - g.base),
            (_, Some(ped)) if (ped..ped + 0x4000).contains(&p) => format!("in the player's character at +{:#x}", p - ped),
            _ => "elsewhere (allocated memory)".to_string(),
        };
        log(&format!("money finder: {p:#x} ({at}): {old} -> {value}{}", if ok { "" } else { " (not written)" }));
    }
    set_status(&format!("Cash set to ${value} in {written} of {} places (the HUD shows it once your cash next changes)", places.len()));
    let _ = std::thread::Builder::new().name("victory-trainer-money-check".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let mut kept = 0;
        let mut kept_at = Vec::new();
        for p in wrote {
            let now = read_u32(p).map_or(-1, |v| v as i32);
            kept += usize::from(now == value);
            if now == value {
                kept_at.push(p);
            }
            log(&format!("money finder: 3 s later {p:#x} holds {now}{}", if now == value { " (kept)" } else { " (the game put it back)" }));
        }
        log(&format!("money finder: {kept} places kept ${value}"));
        if !kept_at.is_empty() {
            cash_learn_now(&kept_at);
        }
    });
}

// ---------------------------------------------------------------------------------------------------------
// OdysseyVI 1.1.3B31, the cash's paths: once the finder's amount has kept in some places, the places are
// traced back to the executable's data (where the title's long-lived objects are found from): pointers in the
// heap to a little before each place, pointers to a little before those, and so on, up to [`CASH_LEVELS`]
// deep, wherever one is in the executable's own writable data. The executable is loaded at the same address
// every run, so the paths work in later runs too (the heap objects move, the paths follow them). They're kept
// in `trainer-cash.txt`, and "Set my cash" follows them all: the amount most of them reach is the cash.

/// A path to the cash: the pointer at `rva` in the image, plus each offset in turn (read a pointer between).
#[derive(Clone, Debug, PartialEq, Eq)]
struct CashPath {
    rva: usize,
    offs: Vec<usize>,
}

impl CashPath {
    /// The place it reaches now, if each pointer on the way is readable and looks like one.
    fn resolve(&self, base: usize) -> Option<usize> {
        let mut at = base.checked_add(self.rva)?;
        for &off in &self.offs {
            let p = read_u64(at)? as usize;
            if !(0x10000..0x8000_0000_0000).contains(&p) {
                return None;
            }
            at = p.checked_add(off)?;
        }
        Some(at)
    }

    fn line(&self) -> String {
        let mut out = format!("{:#x}", self.rva);
        for off in &self.offs {
            out.push_str(&format!(" {off:#x}"));
        }
        out
    }

    fn parse(line: &str) -> Option<Self> {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let mut words = line.split_whitespace().map(|w| usize::from_str_radix(w.trim_start_matches("0x"), 16).ok());
        let rva = words.next()??;
        let offs = words.collect::<Option<Vec<_>>>()?;
        (!offs.is_empty() && offs.len() <= CASH_LEVELS && offs.iter().all(|&o| o <= CASH_REACH)).then_some(CashPath { rva, offs })
    }
}

/// How far before a place (or a pointer on the way) a pointer to it may point: a field in an object.
const CASH_REACH: usize = 0x1000;
/// How many pointers deep paths go.
const CASH_LEVELS: usize = 3;
/// The most pointers kept at each depth (those reaching the nearest first).
const CASH_NODES: usize = 4000;
/// The most paths kept at each depth.
const CASH_PATHS_EACH: usize = 32;

/// The remembered paths (`None` until read from `trainer-cash.txt`).
static CASH_PATHS: Mutex<Option<Vec<CashPath>>> = Mutex::new(None);
/// A trace is running.
static CASH_LEARNING: AtomicBool = AtomicBool::new(false);
/// What the menu last showed as the cash, and when it was read.
static CASH_SHOWN: Mutex<Option<(std::time::Instant, String)>> = Mutex::new(None);

fn cash_file() -> PathBuf {
    match std::env::var_os("LOCALAPPDATA") {
        Some(dir) => PathBuf::from(dir).join("OdysseyVI").join("trainer-cash.txt"),
        None => out_dir().join("trainer-cash.txt"),
    }
}

fn cash_paths() -> Vec<CashPath> {
    let mut paths = CASH_PATHS.lock().unwrap_or_else(|e| e.into_inner());
    paths
        .get_or_insert_with(|| {
            std::fs::read_to_string(cash_file()).map(|t| t.lines().filter_map(CashPath::parse).collect()).unwrap_or_default()
        })
        .clone()
}

/// The cash as most of the paths reach it (more than 0), and the places holding it. `None` when no path
/// reaches a place, or no amount is reached by more paths than any other.
fn cash_read() -> Option<(i32, Vec<usize>)> {
    let game = GAME.get()?;
    let mut seen: std::collections::BTreeMap<i32, std::collections::BTreeSet<usize>> = Default::default();
    for path in cash_paths() {
        if let Some(at) = path.resolve(game.base)
            && let Some(v) = read_u32(at)
            && (1..=i32::MAX as u32).contains(&v)
        {
            seen.entry(v as i32).or_default().insert(at);
        }
    }
    let mut by_count: Vec<(usize, i32)> = seen.iter().map(|(&v, places)| (places.len(), v)).collect();
    by_count.sort_unstable_by(|a, b| b.cmp(a));
    match by_count.as_slice() {
        [] => None,
        [(n, _), (m, _), ..] if n == m => None,
        [(_, v), ..] => Some((*v, seen.remove(v)?.into_iter().collect())),
    }
}

/// The cash for the menu, read at most twice a second.
fn cash_shown() -> String {
    let mut shown = CASH_SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, text)) = shown.as_ref()
        && when.elapsed() < std::time::Duration::from_millis(500)
    {
        return text.clone();
    }
    let text = if CASH_LEARNING.load(Ordering::Relaxed) {
        "learning…".to_string()
    } else {
        match cash_read() {
            Some((v, _)) => format!("${v}"),
            None if cash_paths().is_empty() => "not known yet".to_string(),
            None => "not found".to_string(),
        }
    };
    *shown = Some((std::time::Instant::now(), text.clone()));
    text
}

/// "Set my cash": through the remembered paths, or (before there are any) the money finder's places.
fn cash_set(value: i32) {
    if CASH_LEARNING.load(Ordering::Relaxed) {
        set_status("Still learning where your cash is kept: a moment");
        return;
    }
    let Some((now, places)) = cash_read() else {
        let finder = MONEY.lock().unwrap_or_else(|e| e.into_inner()).0.len();
        if (1..=MONEY_WRITE_MOST).contains(&finder) {
            money_write(value);
        } else if cash_paths().is_empty() {
            set_status("Your cash isn't known yet: use Find my cash once (it's remembered after)");
        } else {
            set_status("Your cash wasn't found this time: use Find my cash again");
        }
        return;
    };
    let mut wrote = Vec::new();
    for &p in &places {
        // Only places still holding the cash read a moment ago.
        if read_u32(p) == Some(now as u32) && write_bytes(p, &value.to_le_bytes()) {
            wrote.push(p);
        }
    }
    log(&format!("cash: ${now} -> ${value} in {} of {} places", wrote.len(), places.len()));
    *CASH_SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    set_status(&if wrote.is_empty() {
        "Your cash changed as it was set: try again".to_string()
    } else {
        format!("Cash set to ${value} (it was ${now}; the HUD shows it once your cash next changes)")
    });
    let _ = std::thread::Builder::new().name("victory-trainer-cash-check".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let kept = wrote.iter().filter(|&&p| read_u32(p) == Some(value as u32)).count();
        log(&format!("cash: 3 s later {kept} of {} places hold ${value}", wrote.len()));
    });
}

/// Traces `kept` (places that kept the amount written) back to the executable on a thread of its own,
/// then remembers the paths.
fn cash_learn_now(kept: &[usize]) {
    let Some(game) = GAME.get() else { return };
    if CASH_LEARNING.swap(true, Ordering::Relaxed) {
        return;
    }
    set_status("Learning where your cash is kept (up to a minute)…");
    let started = std::time::Instant::now();
    let paths = cash_learn((game.base, game.size), kept);
    log(&format!("cash: {} paths from {} places in {:.1} s", paths.len(), kept.len(), started.elapsed().as_secs_f32()));
    for path in &paths {
        log(&format!("cash path: {}", path.line()));
    }
    if paths.is_empty() {
        set_status("Cash set, but where it's kept wasn't found: Find my cash works each time");
    } else {
        let text: String = paths.iter().map(|p| p.line() + "\n").collect();
        let file = cash_file();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&file, format!("# OdysseyVI trainer: where the cash is kept (pointer paths)\n{text}"));
        *CASH_PATHS.lock().unwrap_or_else(|e| e.into_inner()) = Some(paths);
        set_status("Remembered: from now on just use Set my cash");
    }
    *CASH_SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    CASH_LEARNING.store(false, Ordering::Relaxed);
}

/// Paths from the writable data in `image` (base, size) to any of `places`, shortest first.
fn cash_learn(image: (usize, usize), places: &[usize]) -> Vec<CashPath> {
    /// A pointer on the way: where it is, and how far its target is before the next one down (`child`).
    struct Node {
        at: usize,
        off: usize,
        child: Option<usize>,
    }
    let (image_base, image_end) = (image.0, image.0 + image.1);
    let all = writable_regions();
    let mut in_image = Vec::new();
    let mut heap = Vec::new();
    for &(base, size) in &all {
        let end = base + size;
        // The parts inside the image, and the parts outside it.
        let (lo, hi) = (base.max(image_base), end.min(image_end));
        if lo < hi {
            in_image.push((lo, hi - lo));
            if base < lo {
                heap.push((base, lo - base));
            }
            if hi < end {
                heap.push((hi, end - hi));
            }
        } else {
            heap.push((base, size));
        }
    }
    let mut nodes: Vec<Node> = Vec::with_capacity(places.len() + CASH_LEVELS * CASH_NODES);
    nodes.extend(places.iter().map(|&at| Node { at, off: 0, child: None }));
    let mut level: Vec<usize> = (0..nodes.len()).collect();
    let mut buf = vec![0u8; 4 << 20];
    let mut out: Vec<CashPath> = Vec::new();
    let chain = |nodes: &[Node], mut i: usize| {
        let mut offs = Vec::new();
        while let Some(c) = nodes[i].child {
            offs.push(nodes[i].off);
            i = c;
        }
        offs
    };
    for depth in 1..=CASH_LEVELS {
        // This depth's targets by address; a pointer `q` reaches those in [q, q + CASH_REACH].
        let mut targets: Vec<(usize, usize)> = level.iter().map(|&i| (nodes[i].at, i)).collect();
        targets.sort_unstable();
        let (Some(first), Some(last)) = (targets.first(), targets.last()) else { break };
        let (lo, hi) = (first.0.saturating_sub(CASH_REACH), last.0);
        let reached = |q: usize, f: &mut dyn FnMut(usize, usize)| {
            if q < lo || q > hi || !q.is_multiple_of(8) {
                return;
            }
            let from = targets.partition_point(|t| t.0 < q);
            for &(at, i) in targets[from..].iter().take_while(|t| t.0 <= q + CASH_REACH) {
                f(i, at - q);
            }
        };
        // Our own memory holding addresses near the targets (the scan's buffer and lists) isn't a path.
        let ours = [
            (buf.as_ptr() as usize, buf.len()),
            (targets.as_ptr() as usize, targets.len() * 16),
            (nodes.as_ptr() as usize, nodes.capacity() * std::mem::size_of::<Node>()),
        ];
        let mine = |a: usize| ours.iter().any(|&(b, n)| (b..b + n).contains(&a));
        // Roots: pointers in the image's data.
        let mut found: Vec<(usize, usize, usize)> = Vec::new(); // (root offset, rva, target node)
        let mut image_buf = vec![0u8; 1 << 20];
        each_piece(&in_image, &mut image_buf, |at, bytes| {
            for (k, w) in bytes.chunks_exact(8).enumerate() {
                let q = u64::from_le_bytes(w.try_into().unwrap_or_default()) as usize;
                reached(q, &mut |i, off| found.push((off, at + k * 8 - image_base, i)));
            }
            true
        });
        found.sort_unstable();
        for (off, rva, i) in found.into_iter().take(CASH_PATHS_EACH) {
            let mut offs = vec![off];
            offs.extend(chain(&nodes, i));
            out.push(CashPath { rva, offs });
        }
        if depth == CASH_LEVELS {
            break;
        }
        // The next depth: pointers in the heap to a little before this depth's targets.
        let mut next: Vec<(usize, usize, usize)> = Vec::with_capacity(CASH_NODES * 4); // (offset, at, target node)
        let room = next.capacity();
        each_piece(&heap, &mut buf, |at, bytes| {
            for (k, w) in bytes.chunks_exact(8).enumerate() {
                let q = u64::from_le_bytes(w.try_into().unwrap_or_default()) as usize;
                let a = at + k * 8;
                reached(q, &mut |i, off| {
                    if !mine(a) {
                        if next.len() == room {
                            // Full: keep the nearest half and go on.
                            next.sort_unstable();
                            next.truncate(room / 2);
                        }
                        next.push((off, a, i));
                    }
                });
            }
            true
        });
        next.sort_unstable();
        next.truncate(CASH_NODES);
        level.clear();
        for (off, at, child) in next {
            level.push(nodes.len());
            nodes.push(Node { at, off, child: Some(child) });
        }
    }
    // Only paths that still reach one of the places.
    out.retain(|p| p.resolve(image_base).is_some_and(|at| places.contains(&at)));
    out.dedup();
    out
}

// ---------------------------------------------------------------------------------------------------------
// Installing.

/// OdysseyVI 1.1.3B33: puts a `jmp` to `to` (through a stub within reach) at the start of a density getter
/// of the form `vmovss xmm0, [rip+a] ; vmulss xmm0, xmm0, [rip+b] ; ret`, reached from `site` (a call
/// target, perhaps a `jmp` to it), after keeping `a` and `b` in `reads`. Gives the getter's address.
///
/// # Safety
/// `base` is the mapped image, and nothing runs the getter yet.
unsafe fn route_getter(base: usize, site: Site, to: usize, reads: &[AtomicU64; 2]) -> Result<usize, String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let game = GAME.get().ok_or("no game")?;
    let mut at = game.at(site).ok_or("not found")?;
    let image = base..base + game.size;
    let mut code = [0u8; 17];
    if !read_bytes(at, &mut code[..5]) {
        return Err("unreadable".into());
    }
    if code[0] == 0xE9 {
        let rel = i32::from_le_bytes(code[1..5].try_into().map_err(|_| "rel")?);
        at = (at + 5).wrapping_add_signed(rel as isize);
    }
    if !image.contains(&at)
        || !read_bytes(at, &mut code)
        || code[..4] != [0xC5, 0xFA, 0x10, 0x05]
        || code[8..12] != [0xC5, 0xFA, 0x59, 0x05]
        || code[16] != 0xC3
    {
        return Err("its code isn't what was expected".into());
    }
    let a = (at + 8).wrapping_add_signed(i32::from_le_bytes(code[4..8].try_into().map_err(|_| "a")?) as isize);
    let b = (at + 16).wrapping_add_signed(i32::from_le_bytes(code[12..16].try_into().map_err(|_| "b")?) as isize);
    if !image.contains(&a) || !image.contains(&b) {
        return Err("what it reads isn't in the image".into());
    }
    reads[0].store(a as u64, Ordering::Relaxed);
    reads[1].store(b as u64, Ordering::Relaxed);
    let stub = crate::code_stubs::near(at).ok_or("no memory near it")?;
    let jump = crate::code_stubs::jump(at, stub).ok_or("out of reach")?;
    let mut far = [0xFFu8, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    far[6..].copy_from_slice(&(to as u64).to_le_bytes());
    // SAFETY: fresh writable memory of ours; then the getter's first 5 bytes (inside its first
    // instruction, never run again: the jump goes on to ours, which returns to the caller).
    unsafe {
        std::ptr::copy_nonoverlapping(far.as_ptr(), stub as *mut u8, far.len());
        let mut old = 0;
        if VirtualProtect(at as *const _, 5, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("Windows wouldn't make it writable".into());
        }
        std::ptr::copy_nonoverlapping(jump.as_ptr(), at as *mut u8, 5);
        VirtualProtect(at as *const _, 5, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, 5);
    }
    Ok(at)
}

/// Puts a `jmp` to [`density_get`] (through a stub within reach) at the start of the title's density
/// getter, after reading its array's address from the getter's `lea rdx, [rip+disp]`.
///
/// # Safety
/// `base` is the mapped image, and nothing runs the getter yet.
unsafe fn route_density(base: usize) -> Result<(), String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let game = GAME.get().ok_or("no game")?;
    let at = game.at(Site::DensityGet).ok_or("not found")?;
    let mut code = [0u8; 21];
    if !read_bytes(at, &mut code) || code[..5] != [0x83, 0xF9, 0x06, 0x7F, 0x10] || code[7..10] != [0x48, 0x8D, 0x15] {
        return Err("its code isn't what was expected".into());
    }
    let disp = i32::from_le_bytes(code[10..14].try_into().map_err(|_| "disp")?);
    let array = (at + 14).wrapping_add_signed(disp as isize);
    if !(base..base + game.size).contains(&array) {
        return Err("its array isn't in the image".into());
    }
    DENSITY_ARRAY.store(array as u64, Ordering::Relaxed);
    let stub = crate::code_stubs::near(at).ok_or("no memory near it")?;
    let jump = crate::code_stubs::jump(at, stub).ok_or("out of reach")?;
    let mut far = [0xFFu8, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    far[6..].copy_from_slice(&(density_get as extern "win64" fn(i32) -> f32 as usize as u64).to_le_bytes());
    // SAFETY: fresh writable memory of ours; then the getter's first 5 bytes (a whole instruction pair:
    // cmp ecx,6 ; jg), made writable for the write.
    unsafe {
        std::ptr::copy_nonoverlapping(far.as_ptr(), stub as *mut u8, far.len());
        let mut old = 0;
        if VirtualProtect(at as *const _, 5, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("Windows wouldn't make it writable".into());
        }
        std::ptr::copy_nonoverlapping(jump.as_ptr(), at as *mut u8, 5);
        VirtualProtect(at as *const _, 5, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, 5);
    }
    Ok(())
}

/// Finds the title's cheat code in the image mapped at `base` and routes its once-a-frame cheat input
/// call through [`frame_hook`]; starts the hotkey thread. Does nothing without `VICTORY_TRAINER=1`.
///
/// # Safety
/// `base` is the mapped image `info` describes, and no title code runs yet.
pub unsafe fn install(base: usize, info: &victory_pe::ImageInfo) {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if !wanted() {
        return;
    }
    const SCN_MEM_EXECUTE: u32 = 0x2000_0000;
    let image_size = info.size_of_image as usize;
    // SAFETY: the loader calls install before starting the game threads.
    unsafe { graphics::install(base, info) };
    let sites = {
        let code: Vec<(usize, &[u8])> = info
            .sections
            .iter()
            .filter(|s| s.characteristics & SCN_MEM_EXECUTE != 0)
            .filter(|s| s.rva as usize + s.virtual_size as usize <= image_size)
            .map(|s| {
                let (start, len) = (s.rva as usize, s.virtual_size as usize);
                // SAFETY: a section of the mapped image, readable, which nothing writes now.
                (start, unsafe { std::slice::from_raw_parts((base + start) as *const u8, len) })
            })
            .collect();
        // The script hook's natives, written out for whoever wants to call them.
        let natives = find_natives(&code);
        let mut list: Vec<_> = natives.iter().map(|(h, rva)| (*rva, *h)).collect();
        list.sort_unstable();
        let _ = std::fs::create_dir_all(out_dir());
        let _ = std::fs::write(
            out_dir().join("natives.txt"),
            list.iter().map(|(rva, h)| format!("{h:#018x} {rva:#x}\n")).collect::<String>(),
        );
        println!("trainer        script hook: {} natives (natives.txt; Ctrl+F11 runs call.txt)", natives.len());
        // OdysseyVI 1.1.3B43: each command's function start (a few bytes before its check, where it is
        // called from), from the image's table of functions; then the script features' hook, before the
        // recorder (which then leaves that one command as it finds it).
        match script::functions(base) {
            Some(functions) => {
                let entries = script::entries_of(&functions, &natives);
                log(&format!("script hook: {} of {} commands' functions found", entries.len(), natives.len()));
                script::set_entries(base, entries);
            }
            None => log("script hook: the image's table of functions wasn't readable; call.txt and the script features are off"),
        }
        if script::wanted() && script::ENTRIES.get().is_some() {
            // SAFETY: at install, before any title code runs.
            match unsafe { script::hook(base, &natives) } {
                Ok(()) => log("script features: on (they start once the game's scripts run)"),
                Err(why) => log(&format!("script features: off ({why})")),
            }
            // OdysseyVI 1.1.3B46: multiplayer, when the launcher sets a server.
            script::spawn::net::start();
        } else if !script::wanted() {
            log("script features: turned off in the launcher");
        }
        // OdysseyVI 1.1.3B39: the recorder, when the launcher asks for it.
        if std::env::var_os("VICTORY_TRAINER_RECORD").is_some_and(|v| v == "1") {
            // SAFETY: at install, before any title code runs.
            match unsafe { record_install(base, image_size, &natives) } {
                Ok(n) => log(&format!("recorder: {n} of {} script commands recorded (script-calls.txt; Ctrl+F10 marks)", natives.len())),
                Err(why) => log(&format!("recorder: off ({why})")),
            }
        }
        let _ = NATIVES.set(natives);
        resolve(&code, image_size)
    };
    for line in &sites.missing {
        println!("trainer        not found: {line}");
    }
    let (Some(call), Some(update), Some(defer)) =
        (sites.get(Site::HookCall), sites.get(Site::CheatsUpdate), sites.get(Site::Defer))
    else {
        println!("trainer        off: the title's cheat update or its deferred call was not found");
        return;
    };
    let at = base + call;
    // The call's own bytes: E8 07 00 00 00 (the function right after).
    let mut now = [0u8; 5];
    if !read_bytes(at, &mut now) || now != [0xE8, 7, 0, 0, 0] {
        println!("trainer        off: the call is not what was expected");
        return;
    }
    let Some(stub) = crate::code_stubs::near(at) else {
        println!("trainer        off: no free memory near the title's code");
        return;
    };
    let Some(jump) = crate::code_stubs::jump(at, stub) else {
        println!("trainer        off: the hook is out of reach");
        return;
    };
    // jmp [rip + 0] ; the hook's address.
    let mut far = [0xFFu8, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    far[6..].copy_from_slice(&(frame_hook as extern "win64" fn() as usize as u64).to_le_bytes());
    // SAFETY: fresh writable memory of ours.
    unsafe { std::ptr::copy_nonoverlapping(far.as_ptr(), stub as *mut u8, far.len()) };
    let game = Game {
        base,
        size: image_size,
        // SAFETY: the addresses of the title's functions, found by their patterns.
        cheats_update: unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn()>(base + update) },
        // SAFETY: as above.
        defer: unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn(u32, *const Closure)>(base + defer) },
        sites,
    };
    let found = game.sites.count();
    if GAME.set(game).is_err() {
        return;
    }
    // A `call` (E8) to the stub instead of to the function right after.
    let mut call_code = jump;
    call_code[0] = 0xE8;
    let mut old = 0;
    // SAFETY: inside the image's code (found and checked); nothing runs it yet.
    unsafe {
        if VirtualProtect(at as *const _, 5, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            println!("trainer        off: Windows would not make the call writable");
            return;
        }
        std::ptr::copy_nonoverlapping(call_code.as_ptr(), at as *mut u8, 5);
        VirtualProtect(at as *const _, 5, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, 5);
    }
    // The density getter routed through ours (spawn groups held empty read 0).
    // SAFETY: inside the image's code, found and checked; nothing runs it yet.
    match unsafe { route_density(base) } {
        Ok(()) => log("spawn groups: the title's density getter goes through the trainer"),
        Err(why) => log(&format!("spawn groups: the getter wasn't routed ({why}); empty streets won't work")),
    }
    // The traffic and people density getters routed through ours (0 while held empty).
    for (site, to, reads, what) in [
        (Site::TrafficGet, traffic_density as extern "win64" fn() -> f32 as usize, &TRAFFIC_READS, "traffic"),
        (Site::PeopleGet, people_density as extern "win64" fn() -> f32 as usize, &PEOPLE_READS, "people"),
    ] {
        // SAFETY: inside the image's code, found and checked; nothing runs it yet.
        match unsafe { route_getter(base, site, to, reads) } {
            Ok(at) => log(&format!("{what}: the title's density getter (+{:#x}) goes through the trainer", at - base)),
            Err(why) => log(&format!("{what}: the density getter wasn't routed ({why}); no {what} won't work")),
        }
    }
    // OdysseyVI 1.1.3B36: the spawner puts vehicles 10 m ahead and 2 m above the player's middle, where
    // they stayed in the air: the 2 m is read from a float of ours holding 0 instead.
    match unsafe { lower_spawns() } {
        Ok(at) => log(&format!("spawns: put at the player's height (+{:#x})", at - base)),
        Err(why) => log(&format!("spawns: height left as it was ({why})")),
    }
    // The vehicle census (and No traffic's stop of the maker from a description).
    IMAGE_BASE.store(base as u64, Ordering::Relaxed);
    if let Some(at) = GAME.get().and_then(|g| g.at(Site::CheatSpawnReturn)) {
        CHEAT_SPAWN_RETURN.store(at as u64, Ordering::Relaxed);
    }

    for (site, expect, id) in [
        (Site::SpawnFromDescription, &[0x41u8, 0x57, 0x41, 0x56, 0x41, 0x55][..], 0u32),
        (Site::SpawnQueued, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55][..], 2),
        (Site::VehicleMaker, &[0x48, 0x81, 0xEC, 0x88, 0x00, 0x00, 0x00][..], 3),
        (Site::VehicleMaker2, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28][..], 4),
        (Site::FarCar, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55][..], 5),
    ] {
        let name = CENSUS_NAMES[id as usize];
        // SAFETY: the start of the function, found by its own code and checked again; nothing runs it yet.
        match unsafe { census_hook(site, expect, id) } {
            Ok(at) => log(&format!("census: {name} (+{:#x}) counted", at - base)),
            Err(why) => log(&format!("census: {name} not counted ({why})")),
        }
    }
    let _ = std::thread::Builder::new().name("victory-trainer-census".into()).spawn(census_log);
    let flag = |name: &str| std::env::var_os(name).is_some_and(|v| v == "1");
    if flag("VICTORY_TRAINER_EMPTY") {
        POP_OFF.store(POP_ALL, Ordering::Relaxed);
        log("empty streets from the start (VICTORY_TRAINER_EMPTY=1)");
    }
    if flag("VICTORY_TRAINER_NO_TRAFFIC") {
        POP_OFF.fetch_or(POP_TRAFFIC, Ordering::Relaxed);
        log("no traffic from the start (VICTORY_TRAINER_NO_TRAFFIC=1)");
    }
    if flag("VICTORY_TRAINER_NO_PEOPLE") {
        POP_OFF.fetch_or(POP_PEOPLE, Ordering::Relaxed);
        log("no pedestrians from the start (VICTORY_TRAINER_NO_PEOPLE=1)");
    }
    let _ = std::thread::Builder::new().name("victory-trainer-keys".into()).spawn(hotkeys);
    println!(
        "trainer        on ({ENV}=1): {found} of {SITES} things found; Ctrl+F5 heal, Ctrl+F6 clear wanted, Ctrl+F8 vehicle; log in {}",
        out_dir().display()
    );
    log(&format!("on: {found} of {SITES} things found; missing: {:?}", GAME.get().map(|g| &g.sites.missing)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_match_every_word_and_long_pages_get_a_search_row() {
        assert!(matches_search("Vapid Aleutian", "aleu vap"));
        assert!(!matches_search("Vapid Aleutian", "aleu dinka"));
        assert!(matches_search("Anything", "  "));
        let rows = vec![("Banshee".to_string(), String::new(), Pick::Nothing), ("Infernus".to_string(), String::new(), Pick::Nothing)];
        let page = Page::Class(0);
        *SEARCH.lock().unwrap() = None;
        let all = with_search(page, rows.clone());
        assert_eq!((all.len(), all[0].2), (3, Pick::Search));
        *SEARCH.lock().unwrap() = Some((page, "inf".into()));
        let found = with_search(page, rows.clone());
        assert_eq!(found.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), vec!["Search: inf", "Show them all", "Infernus"]);
        // Another page isn't filtered by it, and short pages get no search row.
        assert_eq!(with_search(Page::Class(1), rows.clone()).len(), 3);
        assert_eq!(with_search(Page::Player, rows).len(), 2);
        *SEARCH.lock().unwrap() = None;
    }

    #[test]
    fn places_are_named_found_and_nearest_first() {
        assert_eq!(locations::PLACES.len(), 1414);
        assert!(locations::PLACES.iter().all(|p| usize::from(p.2) < locations::DISTRICTS.len() && usize::from(p.3) < locations::CATEGORIES.len()));
        assert!(locations::DISTRICTS.iter().all(|d| usize::from(d.0) < locations::REGIONS.len()));
        let (x, y) = (locations::PLACES[100].4, locations::PLACES[100].5);
        let near = nearest_places(x, y, 5);
        assert_eq!(near.len(), 5);
        assert!(near[0].1 < 0.01 && near.windows(2).all(|w| w[0].1 <= w[1].1));
        assert!(rows(Page::Places).len() == 2 + locations::REGIONS.len());
        let district_rows: usize = (0..locations::DISTRICTS.len()).map(|d| rows(Page::PlaceDistrict(d as u16)).len() - 1).sum();
        assert_eq!(district_rows, 1414);
    }

    #[test]
    fn the_menu_opens_moves_picks_and_closes() {
        let mut m = Menu { open: true, stack: vec![(Page::Main, 0)], ..Menu::default() };
        m.step(-1);
        assert_eq!(m.page(), (Page::Main, rows(Page::Main).len() - 1));
        m.step(1);
        assert_eq!(m.page(), (Page::Main, 0));
        m.pick();
        assert_eq!(m.page().0, Page::Player);
        // The position row only shows; god mode is the next, on and off by picking it.
        let before = GOD.load(Ordering::Relaxed);
        m.pick();
        assert_eq!(GOD.load(Ordering::Relaxed), before);
        m.step(1);
        m.pick();
        assert_ne!(GOD.load(Ordering::Relaxed), before);
        m.pick();
        assert_eq!(GOD.load(Ordering::Relaxed), before);
        m.back();
        assert_eq!(m.page().0, Page::Main);
        m.back();
        assert!(!m.open);
        // Every page has rows, and the vehicles page one per vehicle cheat.
        for p in [
            Page::Main,
            Page::Player,
            Page::Vehicles,
            Page::World,
            Page::Money,
            Page::MoneyFind,
            Page::Hook,
            Page::Experimental,
            Page::AllVehicles,
            Page::VehicleKind(0),
            Page::PopTest,
            Page::Teleport,
            Page::Spots,
            Page::Weapons,
            Page::ThisVehicle,
            Page::Classes,
            Page::Class(0),
            Page::Class(99),
            Page::Multiplayer,
        ] {
            assert!(!rows(p).is_empty(), "{p:?}");
        }
        // 1.1.3B43: every class has its vehicles, and a class page spawns them by their model keys.
        for (n, class) in vehicles::CLASSES.iter().enumerate() {
            // 1.1.3B53: after the search row.
            let r = rows(Page::Class(n));
            assert_eq!(r[0].2, Pick::Search);
            assert_eq!(r.len() - 1, vehicles::VEHICLES.iter().filter(|v| v.3 == *class).count(), "{class}");
            assert!(r[1..].iter().all(|(_, _, pick)| matches!(pick, Pick::Ask(Request::Model(_)))));
        }
        assert_eq!(rows(Page::Main)[1].0, "Teleport");
    }

    #[test]
    fn every_built_in_vehicle_key_is_its_names_hash() {
        // The key is the low 64 bits of MurmurHash3 x64-128 (seed 0) of the lower-case model name; the
        // title's own two vehicle cheats load these two.
        assert_eq!(model_key("jetmax"), 0x71C4_65A1_4056_5342);
        assert_eq!(model_key("Annihilator"), 0x1D27_91CE_E56C_976B);
        for (key, model, shown, class) in vehicles::VEHICLES {
            assert_eq!(model_key(model), key, "{model}");
            assert!(!shown.is_empty() && shown.is_ascii(), "{model}");
            assert!(vehicles::CLASSES.contains(&class), "{model}");
        }
        let mut keys: Vec<u64> = vehicles::VEHICLES.iter().map(|v| v.0).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), vehicles::VEHICLES.len());
        let elegy = model_key("elegy");
        assert_eq!(vehicle_entry(elegy).map(|e| e.0), Some("elegy"));
        assert_eq!(vehicle_name(elegy), vehicle_entry(elegy).map_or("?", |e| e.1));
    }

    /// MurmurHash3 x64-128, seed 0, low 64 bits of the lower-case name (MandyMenu's `model_hash`).
    fn model_key(name: &str) -> u64 {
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
            let k1 = u64::from_le_bytes(block[..8].try_into().unwrap());
            let k2 = u64::from_le_bytes(block[8..].try_into().unwrap());
            h1 ^= k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
            h1 = h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
            h2 ^= k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
            h2 = h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
        }
        let tail = blocks.remainder();
        let mut padded = [0u8; 16];
        padded[..tail.len()].copy_from_slice(tail);
        let k1 = u64::from_le_bytes(padded[..8].try_into().unwrap());
        let k2 = u64::from_le_bytes(padded[8..].try_into().unwrap());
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

    #[test]
    fn the_money_finder_finds_narrows_and_writes() {
        let value = 0x2B5A_3C9Di32;
        let cash = Box::new(value);
        let at = &*cash as *const i32 as usize;
        let found = money_search(value);
        assert!(found.contains(&at), "{} places, not {at:#x}", found.len());
        *MONEY.lock().unwrap() = (found, false);
        // SAFETY: our own box.
        unsafe { (at as *mut i32).write_volatile(value + 7) };
        let left = money_narrow(value + 7);
        assert!(left.contains(&at));
        *MONEY.lock().unwrap() = (vec![at], false);
        MONEY_LAST.store(value + 7, Ordering::Relaxed);
        money_write(1234);
        assert_eq!(*cash, 1234);
        money_reset();
        assert!(MONEY.lock().unwrap().0.is_empty());
        assert_eq!(rows(Page::MoneyFind).len(), 4);
        assert_eq!(rows(Page::Money).len(), 3);
    }

    #[test]
    fn a_census_stub_counts_then_runs_or_stops() {
        let stub = census_stub(&[0x41, 0x57, 0x41, 0x56, 0x41, 0x55], 2, 0x1_4000_1006);
        // push rcx, push rdx, push r8, push r9, mov rcx,[rsp+0x20], mov edx,2
        assert_eq!(
            &stub[..22],
            &[0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x8B, 0x4C, 0x24, 0x20, 0x4C, 0x8B, 0x44, 0x24, 0x08, 0x4C, 0x8B, 0x4C, 0x24, 0x18, 0xBA]
        );
        assert_eq!(&stub[22..26], &2u32.to_le_bytes());
        // The stop: test al,al ; je +6 ; mov eax,-1 ; ret ; then the prologue and the jump back.
        let t = stub.windows(4).position(|w| w == [0x84, 0xC0, 0x74, 0x06]).unwrap();
        assert_eq!(&stub[t + 4..t + 10], &[0xB8, 0xFF, 0xFF, 0xFF, 0xFF, 0xC3]);
        assert_eq!(&stub[t + 10..t + 16], &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55]);
        assert_eq!(&stub[t + 16..t + 22], &[0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(&stub[t + 22..], &0x1_4000_1006u64.to_le_bytes());
        // Counting: one place per call site, and a stop only for the maker with No traffic on.
        let before = POP_OFF.load(Ordering::Relaxed);
        POP_OFF.store(0, Ordering::Relaxed);
        assert!(!census_note(0x1234, 1, 0, 0));
        assert!(!census_note(0x1234, 1, 0, 0));
        let n = CENSUS.iter().find(|(k, _)| k.load(Ordering::Relaxed) == (1 << 48) | 0x1234).map(|(_, n)| n.load(Ordering::Relaxed));
        assert_eq!(n, Some(2));
        POP_OFF.store(POP_TRAFFIC, Ordering::Relaxed);
        assert!(census_note(0x99, 0, 0, 0));
        assert!(!census_note(0x99, 1, 0, 0));
        // The maker: stopped, except for the cheat spawner's own call.
        CHEAT_SPAWN_RETURN.store(0x77, Ordering::Relaxed);
        assert!(census_note(0x99, 3, 0, 0));
        assert!(!census_note(0x77, 3, 0, 0));
        assert!(census_note(0x99, 4, 0, 0));
        assert!(census_note(0x99, 5, 0, 0));
        POP_OFF.store(before, Ordering::Relaxed);
    }

    #[test]
    fn the_cash_is_traced_back_to_the_image() {
        // image -> object A (+0x18) -> object B (+0x40) -> the cash.
        static ROOT: AtomicU64 = AtomicU64::new(0);
        let cash = Box::new([0i32; 32]);
        let b = Box::new([0u64; 16]);
        let a = Box::new([0u64; 8]);
        let cash_at = &cash[0x40 / 4] as *const i32 as usize;
        let b_at = b.as_ptr() as usize;
        let a_at = a.as_ptr() as usize;
        // SAFETY: our own boxes, written through their addresses so nothing else holds a copy.
        unsafe {
            ((b_at + 0x10) as *mut u64).write_volatile(cash.as_ptr() as u64);
            ((a_at + 0x18) as *mut u64).write_volatile(b_at as u64);
        }
        ROOT.store(a_at as u64, Ordering::SeqCst);
        let image = (&ROOT as *const AtomicU64 as usize, 8);
        let paths = cash_learn(image, &[cash_at]);
        let want = CashPath { rva: 0, offs: vec![0x18, 0x10, 0x40] };
        assert!(paths.contains(&want), "{paths:?}");
        assert_eq!(want.resolve(image.0), Some(cash_at));
        assert_eq!(CashPath::parse(&want.line()), Some(want));
        assert_eq!(CashPath::parse("# x"), None);
        drop((a, b, cash));
    }

    #[test]
    fn natives_are_found_by_their_own_code() {
        // cmp dword [rcx+0x10], 0 ; ... ; mov rcx, imm64 ; mov [rax], rcx
        let mut code = vec![0xCCu8; 16];
        code.extend([0x83, 0x79, 0x10, 0x00, 0x90, 0x90]);
        code.extend([0x48, 0xB9, 0xBB, 0xCE, 0x5F, 0xB8, 0xC5, 0xAF, 0xEC, 0x73, 0x48, 0x89, 0x08]);
        let found = find_natives(&[(0x1000, &code[..])]);
        assert_eq!(found.get(&0x73ecafc5b85fcebb), Some(&(0x1000 + 16)));
        assert_eq!(parse_call("0x73ecafc5b85fcebb 1 2.5 \"hi\" 0x10").map(|(h, a)| (h, a.len(), a[0], a[1], a[3])),
            Some((0x73ecafc5b85fcebb, 4, 1, u64::from(2.5f32.to_bits()), 0x10)));
        assert_eq!(parse_call("# note"), None);
    }

    #[test]
    fn patterns_read_and_find() {
        for place in PLACES {
            assert!(parse(place.pattern).is_some(), "{}", place.what);
        }
        let p = parse("AA ?? CC").unwrap();
        assert_eq!(find(&p, &[0, 0xAA, 1, 0xCC, 0xAA, 2, 0xCC], 5), vec![1, 4]);
        assert_eq!(find(&p, &[0xAA, 1], 5), Vec::<usize>::new());
    }

    #[test]
    fn a_place_is_taken_from_its_code() {
        let place = &PLACES[0];
        let bytes: Vec<u8> = parse(place.pattern).unwrap().into_iter().map(|b| b.unwrap_or(0)).collect();
        let mut code = vec![0xCCu8; 0x100];
        code.extend(&bytes);
        code.extend(vec![0xCC; 0x100]);
        let sites = resolve(&[(0x1000, &code[..])], 0x10_0000);
        assert_eq!(sites.get(Site::HookCall), Some(0x1000 + 0x100 + 4));
        assert_eq!(sites.get(Site::CheatsUpdate), Some(0x1000 + 0x100 + 16));
    }

    #[test]
    fn text_in_a_model_info_is_found_where_it_ends_in_a_zero() {
        let mut b = vec![0u8; 64];
        b[8..13].copy_from_slice(b"ADDER");
        b[20..23].copy_from_slice(b"ABC");
        b[30..36].copy_from_slice(b"no_end");
        b[36] = 0x01;
        assert_eq!(inline_text(&b), vec![(8, "ADDER".to_string())]);
    }

    #[test]
    fn arguments_are_shown_as_numbers_floats_or_hashes() {
        assert_eq!(show_arg(5), "5");
        assert_eq!(show_arg((-1i64) as u64), "-1");
        assert_eq!(show_arg(25.5f32.to_bits() as u64), "25.5f");
        assert_eq!(show_arg(0x1234_5678_9abc_def0), "0x123456789abcdef0");
    }

    #[test]
    fn the_recorder_stub_runs_the_check_and_goes_back() {
        let at = 0x1_4000_1000usize;
        let stub = 0x1_4800_0000usize;
        let seven = [0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE];
        let c = record_stub(stub, 3, at, &seven).expect("a stub");
        assert!(c.windows(7).any(|w| w == seven));
        assert_eq!(&c[c.len() - 8..], &((at + 7) as u64).to_le_bytes());
        // The short js becomes a long one to the same place.
        let six = [0x83, 0x79, 0x10, 0x00, 0x78, 0x10];
        let c = record_stub(stub, 3, at, &six).expect("a stub");
        let j = c.windows(2).position(|w| w == [0x0F, 0x88]).expect("a long js");
        let rel = i32::from_le_bytes(c[j + 2..j + 6].try_into().unwrap());
        assert_eq!((stub + j + 6) as i64 + rel as i64, (at + 6 + 0x10) as i64);
        assert!(record_stub(stub, 3, at, &[0x90; 5]).is_none());
    }

    #[test]
    fn population_test_rows_cycle_and_let_go() {
        // Nothing found outside the game: the rows say so and holds don't change.
        assert_eq!(pop_test_rows().len(), POP_TEST.len());
        assert_eq!(pop_test_next(0), "not found in this build");
        assert_eq!(POP_HOLD[0].load(Ordering::Relaxed), -1);
    }

    #[test]
    fn vehicle_types_are_named_where_known() {
        assert_eq!(vehicle_kind_label(9), "Boats");
        assert_eq!(vehicle_kind_label(13), "Trains");
        assert_eq!(vehicle_kind_label(0), "Type 0");
        assert_eq!(title(Page::VehicleKind(5)), "Helicopters");
        assert_eq!(title(Page::VehicleKind(4)), "Vehicles of type 4");
    }

    #[test]
    fn a_position_is_read_on_the_whole_map() {
        let mut row = [0u8; 16];
        row[0..4].copy_from_slice(&(-29.25f32).to_le_bytes());
        row[4..8].copy_from_slice(&3.5f32.to_le_bytes());
        row[8..12].copy_from_slice(&4.0f32.to_le_bytes());
        row[12..14].copy_from_slice(&(-10i16).to_le_bytes());
        row[14..16].copy_from_slice(&7i16.to_le_bytes());
        assert_eq!(world_position(&row), Some((-29.25 - 320.0, 3.5 + 224.0, 4.0)));
    }
}
