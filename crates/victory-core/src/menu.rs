//! OdysseyVI 1.1.3B25: what an in-game menu shows, shared between who builds it (the trainer, in the
//! loader) and who draws it (the overlay's window, in the GPU crate). [`show`] puts a view up,
//! [`hide`] takes it down; [`current`] gives the view and a number that changes with every change.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// One row of a menu: what it is, and its value or state at the right ("On", "Off", "›" ...).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub value: String,
}

/// A menu page as drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub title: String,
    pub rows: Vec<Row>,
    pub selected: usize,
    /// A line under the rows: what the last action did.
    pub status: String,
    /// The keys, at the foot.
    pub hint: String,
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// Puts `view` up (or replaces the one up).
pub fn show(view: View) {
    let mut now = VIEW.lock().unwrap_or_else(|e| e.into_inner());
    if now.as_ref() != Some(&view) {
        *now = Some(view);
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

/// Takes the menu down.
pub fn hide() {
    let mut now = VIEW.lock().unwrap_or_else(|e| e.into_inner());
    if now.take().is_some() {
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

/// Whether a menu is up.
pub fn open() -> bool {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// The number of changes so far and the view up now, if any.
pub fn current() -> (u64, Option<View>) {
    let now = VIEW.lock().unwrap_or_else(|e| e.into_inner());
    (CHANGES.load(Ordering::Relaxed), now.clone())
}

/// OdysseyVI 1.1.3B49: a name drawn over someone in the game (another multiplayer player): its text and
/// where on the game's picture, from 0 to 1 across and down (the bottom middle of the name sits there).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tag {
    pub text: String,
    pub x: f32,
    pub y: f32,
}

/// The names up now and when they were last set.
static TAGS: Mutex<Option<(std::time::Instant, Vec<Tag>)>> = Mutex::new(None);

/// How long names last without being set again (so they go when the game stops setting them, paused or
/// closed).
const TAGS_LAST: std::time::Duration = std::time::Duration::from_millis(300);

/// Puts these names up in place of the ones up (none: takes them all down).
pub fn set_tags(tags: Vec<Tag>) {
    *TAGS.lock().unwrap_or_else(|e| e.into_inner()) = if tags.is_empty() { None } else { Some((std::time::Instant::now(), tags)) };
}

/// The names up now (none once they've gone unset for a moment).
pub fn tags() -> Vec<Tag> {
    match TAGS.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some((when, tags)) if when.elapsed() < TAGS_LAST => tags.clone(),
        _ => Vec::new(),
    }
}

/// OdysseyVI 1.1.3B51: another player on the radar: their name, and where they are from this player in
/// metres, to the right (`right`) and ahead (`ahead`) of the way this player faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dot {
    pub label: String,
    pub right: f32,
    pub ahead: f32,
    /// In a vehicle.
    pub driving: bool,
    /// OdysseyVI 1.1.3B55: a ping or shared waypoint, not a player.
    pub marker: bool,
}

/// The radar: the others around this player (empty: no one else yet), up while it's being set.
static RADAR: Mutex<Option<(std::time::Instant, Vec<Dot>)>> = Mutex::new(None);

/// Puts the radar up with these players on it (None: takes it down).
pub fn set_radar(dots: Option<Vec<Dot>>) {
    *RADAR.lock().unwrap_or_else(|e| e.into_inner()) = dots.map(|d| (std::time::Instant::now(), d));
}

/// The radar, while it's up (it goes when it isn't set for a moment).
pub fn radar() -> Option<Vec<Dot>> {
    match RADAR.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some((when, dots)) if when.elapsed() < TAGS_LAST => Some(dots.clone()),
        _ => None,
    }
}

/// OdysseyVI 1.1.3B59: one row of the multiplayer scoreboard (shown while PageUp is held): a player's number,
/// name and delay to the server (ms), and whether it's this player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardRow {
    pub id: u16,
    pub name: String,
    pub ping: Option<u16>,
    pub me: bool,
}

/// The scoreboard: its title (the server) and rows, while the trainer is on a server.
static BOARD: Mutex<Option<(std::time::Instant, String, Vec<BoardRow>)>> = Mutex::new(None);

pub fn set_board(board: Option<(String, Vec<BoardRow>)>) {
    *BOARD.lock().unwrap_or_else(|e| e.into_inner()) = board.map(|(t, r)| (std::time::Instant::now(), t, r));
}

/// The scoreboard, while it's being set (it goes a second after it isn't).
pub fn board() -> Option<(String, Vec<BoardRow>)> {
    match BOARD.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some((when, t, rows)) if when.elapsed() < std::time::Duration::from_secs(1) => Some((t.clone(), rows.clone())),
        _ => None,
    }
}

/// OdysseyVI 1.1.3B53: typing a search for a long menu page. The trainer opens it ([`search_open`]); the
/// overlay's keyboard hook types into it ([`search_type`], [`search_back`]) and closes it ([`search_submit`]
/// on Enter, [`search_cancel`] on Esc); the trainer filters its rows by [`search_poll`] as it's typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Search {
    /// Being typed: the text so far.
    Typing(String),
    /// Enter: keep this filter.
    Done(String),
    /// Esc: no filter.
    Cancelled,
}

/// The longest search.
pub const SEARCH_MAX: usize = 40;

static SEARCH: Mutex<Option<Search>> = Mutex::new(None);

/// Opens the search line with `start` typed already.
pub fn search_open(start: &str) {
    *SEARCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(Search::Typing(start.chars().take(SEARCH_MAX).collect()));
    CHANGES.fetch_add(1, Ordering::Relaxed);
}

/// Whether the search line is open (the keyboard goes to it).
pub fn search_is_typing() -> bool {
    matches!(*SEARCH.lock().unwrap_or_else(|e| e.into_inner()), Some(Search::Typing(_)))
}

fn search_edit(f: impl FnOnce(&mut String)) {
    if let Some(Search::Typing(t)) = SEARCH.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        f(t);
    }
}

/// A letter typed into the search (printable characters only).
pub fn search_type(ch: char) {
    if !ch.is_control() {
        search_edit(|t| {
            if t.chars().count() < SEARCH_MAX {
                t.push(ch);
            }
        });
    }
}

pub fn search_back() {
    search_edit(|t| {
        t.pop();
    });
}

/// Enter: the search is kept.
pub fn search_submit() {
    let mut s = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(Search::Typing(t)) = s.as_ref() {
        *s = Some(Search::Done(t.trim().to_string()));
    }
}

/// Esc: the search is dropped.
pub fn search_cancel() {
    let mut s = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
    if s.is_some() {
        *s = Some(Search::Cancelled);
    }
}

/// The search as it stands: while typing, the text (left in place); once done or cancelled, that (once).
pub fn search_poll() -> Option<Search> {
    let mut s = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
    match s.as_ref() {
        Some(Search::Typing(_)) => s.clone(),
        Some(_) => s.take(),
        None => None,
    }
}

/// OdysseyVI 1.1.3B53: the first controller's buttons (the game's input reads them; the trainer's menu uses
/// them), in the game input layout ([`pad_button`]), and whether the menu has the controller: then the game
/// doesn't see the menu's buttons.
static PAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static PAD_OWNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The controller buttons, as the game input layout numbers them.
pub mod pad_button {
    pub const MENU: u32 = 0x1;
    pub const VIEW: u32 = 0x2;
    pub const A: u32 = 0x4;
    pub const B: u32 = 0x8;
    pub const X: u32 = 0x10;
    pub const Y: u32 = 0x20;
    pub const UP: u32 = 0x40;
    pub const DOWN: u32 = 0x80;
    pub const LEFT: u32 = 0x100;
    pub const RIGHT: u32 = 0x200;
    pub const LEFT_SHOULDER: u32 = 0x400;
    pub const RIGHT_SHOULDER: u32 = 0x800;
    /// What the menu uses while it's open (kept from the game then).
    pub const MENU_USES: u32 = A | B | UP | DOWN | LEFT | RIGHT;
}

pub fn set_pad(buttons: u32) {
    PAD.store(buttons, Ordering::Relaxed);
}

pub fn pad() -> u32 {
    PAD.load(Ordering::Relaxed)
}

pub fn set_pad_owned(owned: bool) {
    PAD_OWNED.store(owned, Ordering::Relaxed);
}

pub fn pad_owned() -> bool {
    PAD_OWNED.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_is_typed_kept_or_dropped() {
        search_open("ab");
        assert!(search_is_typing());
        search_type('c');
        search_type('\u{8}');
        search_back();
        search_type('d');
        assert_eq!(search_poll(), Some(Search::Typing("abd".into())));
        assert_eq!(search_poll(), Some(Search::Typing("abd".into())), "left in place while typing");
        search_type(' ');
        search_submit();
        assert!(!search_is_typing());
        assert_eq!(search_poll(), Some(Search::Done("abd".into())));
        assert_eq!(search_poll(), None, "taken once");
        search_open(&"x".repeat(80));
        search_type('y');
        assert!(matches!(search_poll(), Some(Search::Typing(t)) if t.len() == SEARCH_MAX));
        search_cancel();
        assert_eq!(search_poll(), Some(Search::Cancelled));
        search_type('z');
        assert_eq!(search_poll(), None);
    }

    #[test]
    fn the_radar_is_up_while_set() {
        set_radar(Some(vec![Dot { label: "Ann".into(), right: 3.0, ahead: -4.0, driving: false, marker: false }]));
        assert_eq!(radar().map(|d| d.len()), Some(1));
        set_radar(Some(Vec::new()));
        assert_eq!(radar(), Some(Vec::new()));
        set_radar(None);
        assert_eq!(radar(), None);
    }

    #[test]
    fn names_are_set_replaced_and_go_stale() {
        set_tags(vec![Tag { text: "Jamie".into(), x: 0.5, y: 0.4 }]);
        assert_eq!(tags().len(), 1);
        set_tags(Vec::new());
        assert!(tags().is_empty());
        *TAGS.lock().unwrap() = Some((std::time::Instant::now() - TAGS_LAST * 2, vec![Tag::default()]));
        assert!(tags().is_empty());
    }

    #[test]
    fn showing_hiding_and_changes() {
        hide();
        let (n0, v) = current();
        assert!(v.is_none());
        let view = View { title: "T".into(), rows: vec![Row { label: "a".into(), value: "On".into() }], ..View::default() };
        show(view.clone());
        assert!(open());
        let (n1, v) = current();
        assert_eq!(v, Some(view.clone()));
        assert!(n1 > n0);
        // The same view again is no change.
        show(view);
        assert_eq!(current().0, n1);
        hide();
        assert!(!open());
        assert!(current().0 > n1);
    }
}
