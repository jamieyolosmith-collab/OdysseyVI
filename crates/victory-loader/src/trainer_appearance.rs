//! OdysseyVI 1.1.3B66: what a player looks like, shared with the others.
//!
//! Three parts, in the order they can actually work:
//!
//! - **Their vehicle's livery and extras.** The game has commands for both ([`id::SET_VEHICLE_LIVERY`],
//!   [`id::SET_VEHICLE_EXTRA`]); B61 looked for a paint or per-slot mod setter and found none, and the public
//!   table has none either, so paint and mods stay unshared.
//! - **Their model.** [`id::SET_PLAYER_MODEL`], [`id::REQUEST_MODEL`] and [`id::HAS_MODEL_LOADED`] let a copy be
//!   given a model its owner chose, for model swaps and NPC skins.
//! - **Their wardrobe, as inventory item ids.** Sent, kept and shown in the name tag. *Not* put on their person:
//!   a copy is a plain ped with no inventory, so there is nothing to equip. See `B66.md`.
//!
//! The ids below come from the public GTA VI native table (`NotHGM/gta6-hash-database`,
//! `data/natives/natives.tsv`, MIT for the repository's own work), names merged from OnlyMoisties' PS5 table,
//! openrage's Xbox 1.0.2.1 listing and RAGEngineer's database. Each row's grade is kept beside it: none of these
//! is "confirmed", so each call site checks its effect and says so when the game ignores it, the way the trainer
//! already does elsewhere.
//!
//! The bag key and the encoding are in this file so both ends agree without touching `mp_proto.rs`: B66 adds no
//! message and moves no protocol version, so a B65 server passes these bags on unchanged.

#![allow(dead_code)] // the vehicle ids and VehicleLook are called by B66b's Multiplayer page.

/// The commands B66 needs, with the grade of their name in the public table.
pub(crate) mod id {
    /// `SET_VEHICLE_LIVERY` (VEHICLE). `openrage:model-verified-medium`; carries a return value.
    pub const SET_VEHICLE_LIVERY: u64 = 0xED60_C59F_F0F9_6510;
    /// `SET_VEHICLE_EXTRA` (VEHICLE): `(Entity veh, int extraId, BOOL p2)`; also named
    /// `_ACTIVATE_VEHICLE_FLAG_OVERRIDE` by OnlyMoisties. `onlymoisties:likely`, `openrage:exe-behaviour-medium`.
    pub const SET_VEHICLE_EXTRA: u64 = 0xADAB_D80B_915E_D8C2;
    /// `SET_VEHICLE_MOD_KIT` (VEHICLE). `openrage:model-verified-medium`. Known before B66; here so one table
    /// holds everything the appearance code calls.
    pub const SET_VEHICLE_MOD_KIT: u64 = 0x3A33_F4F9_46FA_55EE;
    /// `SET_PLAYER_MODEL` (PLAYER). `openrage:listing`, `ragengineer`.
    pub const SET_PLAYER_MODEL: u64 = 0x895C_EAF9_12BF_C7FF;
    /// `REQUEST_MODEL` (STREAMING): `(Hash model)`. `openrage:listing`, `ragengineer`.
    pub const REQUEST_MODEL: u64 = 0x9DB9_03CF_05D7_01C5;
    /// `HAS_MODEL_LOADED` (STREAMING). `openrage:listing`, `ragengineer`.
    pub const HAS_MODEL_LOADED: u64 = 0x622A_2E49_ED7C_4747;
    /// `SET_MODEL_AS_NO_LONGER_NEEDED` (STREAMING). `openrage:listing`, `ragengineer`.
    pub const SET_MODEL_AS_NO_LONGER_NEEDED: u64 = 0xD742_B065_B526_9106;
    /// `IS_MODEL_IN_CDIMAGE` (STREAMING). `openrage:listing`, `ragengineer`.
    pub const IS_MODEL_IN_CDIMAGE: u64 = 0x8E93_0071_290C_4928;

    /// Every command here, for the hook's check (the pattern `trainer_story::ids` uses).
    pub const ALL: [u64; 8] = [
        SET_VEHICLE_LIVERY,
        SET_VEHICLE_EXTRA,
        SET_VEHICLE_MOD_KIT,
        SET_PLAYER_MODEL,
        REQUEST_MODEL,
        HAS_MODEL_LOADED,
        SET_MODEL_AS_NO_LONGER_NEEDED,
        IS_MODEL_IN_CDIMAGE,
    ];
}

pub(crate) fn ids() -> &'static [u64] {
    &id::ALL
}

/// The state bag a player's wardrobe travels in (player scope, no entity). A string value, so it crosses the
/// wire as `Msg::Data` exactly as it is.
pub(crate) const BAG_KEY: &str = "wardrobe";
/// The most bytes in a bag's key or value: `mp_proto::DATA_MAX`.
pub(crate) const BAG_MAX: usize = 96;
/// The most item ids one bag holds: 18 ids are 576 bits, and 6 bits a character, so 96 characters exactly.
pub(crate) const MAX_PIECES: usize = 18;

/// The characters ids are written in: base 64, no padding. Every one is printable ASCII, which `clean_bag`
/// keeps and `Reader::bag` accepts.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A worn wardrobe as one bag value: each item id 32 bits, packed most significant first, 6 bits a character.
/// At most [`MAX_PIECES`] are written; the rest are dropped (an outfit that long isn't one).
pub(crate) fn encode(items: &[u32]) -> String {
    let mut out = String::with_capacity(MAX_PIECES * 6);
    let mut acc: u64 = 0;
    let mut bits: u32 = 0;
    for &item in items.iter().take(MAX_PIECES) {
        acc = (acc << 32) | u64::from(item);
        bits += 32;
        while bits >= 6 {
            bits -= 6;
            out.push(ALPHABET[((acc >> bits) & 0x3F) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((acc << (6 - bits)) & 0x3F) as usize] as char);
    }
    out
}

/// The item ids in a bag value, as [`encode`] wrote them. Empty when the text isn't one (a script's bag, an
/// older version's, a typo), so a bad value costs the wardrobe and nothing else.
pub(crate) fn decode(text: &str) -> Vec<u32> {
    let mut out = Vec::with_capacity(MAX_PIECES);
    let mut acc: u64 = 0;
    let mut bits: u32 = 0;
    for c in text.bytes() {
        let Some(v) = ALPHABET.iter().position(|&a| a == c) else {
            return Vec::new();
        };
        acc = (acc << 6) | v as u64;
        bits += 6;
        if bits >= 32 {
            bits -= 32;
            out.push(((acc >> bits) & 0xFFFF_FFFF) as u32);
        }
    }
    out
}

/// Whether a wardrobe can travel in one bag as it is.
pub(crate) fn fits(items: &[u32]) -> bool {
    items.len() <= MAX_PIECES && encode(items).len() <= BAG_MAX
}

/// 1.1.3B67: the state bag a player's chosen vehicle look travels in.
pub(crate) const LOOK_KEY: &str = "look";

/// A look as a bag value: `livery=3 extras=5`, either left out when it wasn't said.
pub(crate) fn encode_look(livery: Option<i32>, extras: Option<u16>) -> String {
    let mut out = String::new();
    if let Some(l) = livery {
        out += &format!("livery={l}");
    }
    if let Some(e) = extras {
        if !out.is_empty() {
            out.push(' ');
        }
        out += &format!("extras={e}");
    }
    out
}

/// The look in a bag value, as [`encode_look`] wrote it; nothing known when it isn't one.
pub(crate) fn decode_look(text: &str) -> VehicleLook {
    let mut look = VehicleLook::default();
    for part in text.split_whitespace() {
        if let Some(n) = part.strip_prefix("livery=").and_then(|n| n.parse::<i32>().ok()) {
            look.livery = Some(n.clamp(-1, 63));
        } else if let Some(n) = part.strip_prefix("extras=").and_then(|n| n.parse::<u16>().ok()) {
            look.extras = n;
            look.extras_known = true;
        }
    }
    look
}

/// What was last heard of a player's vehicle's appearance. `livery` and `extras` of `None` are "not said", which
/// is not the same as the game's own "none" (0), so a player who never shared one is left alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct VehicleLook {
    /// The livery, or `None` when their game couldn't read one.
    pub livery: Option<i32>,
    /// Which extras are on: a bit a slot, the game's numbering 1 to 15 (bit 0 is extra 1, as in the game's own
    /// `SET_VEHICLE_EXTRA` slots and `doors`/`tyres` in a state).
    pub extras: u16,
    /// Whether `extras` means anything yet.
    pub extras_known: bool,
}

impl VehicleLook {
    /// The extras to switch on, and the ones to switch off, from what the game has now.
    pub(crate) fn extras_to_apply(&self, now: u16) -> (u16, u16) {
        if self.extras_known { (self.extras & !now, now & !self.extras) } else { (0, 0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wardrobe_goes_and_comes_back_the_same() {
        let all: Vec<u32> = (0..MAX_PIECES as u32).map(|n| 0x4F31_C2D3u32.wrapping_add(n * 7919)).collect();
        assert_eq!(decode(&encode(&all)), all);
        assert_eq!(encode(&all).len(), BAG_MAX);
        assert!(fits(&all));
    }

    #[test]
    fn an_empty_wardrobe_is_empty_and_fits() {
        assert_eq!(encode(&[]), "");
        assert_eq!(decode(""), Vec::<u32>::new());
        assert!(fits(&[]));
    }

    #[test]
    fn too_many_pieces_are_cut_to_the_bag_and_the_rest_dropped() {
        let more: Vec<u32> = (0..40).collect();
        assert!(!fits(&more));
        let kept = decode(&encode(&more));
        assert_eq!(kept.len(), MAX_PIECES);
        assert_eq!(kept, more[..MAX_PIECES]);
    }

    #[test]
    fn a_value_that_is_not_a_wardrobe_decodes_to_nothing() {
        assert_eq!(decode("police:3"), Vec::<u32>::new());
        assert_eq!(decode("AAAA AAAA"), Vec::<u32>::new());
        assert_eq!(decode("===="), Vec::<u32>::new());
    }

    #[test]
    fn every_character_written_is_plain_ascii() {
        let text = encode(&[u32::MAX, 0, 0xDEAD_BEEF]);
        assert!(text.chars().all(|c| c.is_ascii_graphic()));
        assert!(text.len() <= BAG_MAX);
    }

    #[test]
    fn a_look_goes_and_comes_back_the_same() {
        let look = VehicleLook { livery: Some(7), extras: 0b1010, extras_known: true };
        let back = decode_look(&encode_look(look.livery, Some(look.extras)));
        assert_eq!(back.livery, look.livery);
        assert_eq!(back.extras, look.extras);
        assert_eq!(decode_look(""), VehicleLook::default());
        assert_eq!(decode_look("nonsense").livery, None);
        assert_eq!(decode_look("livery=99").livery, Some(63));
    }

    #[test]
    fn extras_are_switched_on_and_off_from_what_the_game_has() {
        let look = VehicleLook { livery: Some(3), extras: 0b0000_0000_0000_0101, extras_known: true };
        assert_eq!(look.extras_to_apply(0b0000_0000_0000_0011), (0b100, 0b010));
        let unknown = VehicleLook { livery: None, extras: 0, extras_known: false };
        assert_eq!(unknown.extras_to_apply(0b1111), (0, 0));
    }
}
