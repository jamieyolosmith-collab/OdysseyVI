//! OdysseyVI 1.1.3B51: multiplayer chat, shared between the trainer (which sends and receives the lines, in
//! the loader) and the overlay (which shows them and takes the typing, in the GPU crate).
//!
//! The trainer turns chat on once it's in a room ([`set_enabled`]), adds every line said ([`push`]) and
//! sends what this player says ([`take_outbox`]). The overlay opens the typing line on T ([`open`]), adds
//! letters ([`type_char`]), and on Enter hands the line over ([`submit`]); it draws [`view`].

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The longest line that can be typed (the same as the multiplayer messages carry).
pub const LINE_MAX: usize = 120;
/// Lines kept.
const KEPT: usize = 50;
/// How long the last lines stay up after they're said, when not typing.
pub const SHOWN_FOR: Duration = Duration::from_secs(15);

/// One line said: by whom (empty for a note from OdysseyVI itself), what, and when it came.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub from: String,
    pub text: String,
    pub at: Instant,
    /// Said by this player.
    pub mine: bool,
}

#[derive(Default)]
struct Chat {
    lines: VecDeque<Line>,
    typing: Option<String>,
    outbox: Vec<String>,
}

static CHAT: Mutex<Option<Chat>> = Mutex::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);
static CHANGES: AtomicU64 = AtomicU64::new(0);

fn with<R>(f: impl FnOnce(&mut Chat) -> R) -> R {
    let mut g = CHAT.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Chat::default))
}

fn changed() {
    CHANGES.fetch_add(1, Ordering::Relaxed);
}

/// Chat on (in a room) or off. Off also closes the typing line.
pub fn set_enabled(on: bool) {
    if ENABLED.swap(on, Ordering::Relaxed) != on {
        if !on {
            with(|c| c.typing = None);
        }
        changed();
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// A line said (by another player, or by this one once sent).
pub fn push(from: &str, text: &str, mine: bool) {
    let text: String = text.chars().filter(|c| !c.is_control()).take(LINE_MAX).collect();
    if text.trim().is_empty() {
        return;
    }
    with(|c| {
        c.lines.push_back(Line { from: from.to_string(), text, at: Instant::now(), mine });
        while c.lines.len() > KEPT {
            c.lines.pop_front();
        }
    });
    changed();
}

/// Starts typing a line (when chat is on); whether it's open now.
pub fn open() -> bool {
    if !enabled() {
        return false;
    }
    with(|c| {
        if c.typing.is_none() {
            c.typing = Some(String::new());
        }
    });
    changed();
    true
}

/// Stops typing, dropping what was typed.
pub fn close() {
    with(|c| c.typing = None);
    changed();
}

/// What's being typed, while the typing line is open.
pub fn typing() -> Option<String> {
    with(|c| c.typing.clone())
}

pub fn is_typing() -> bool {
    with(|c| c.typing.is_some())
}

/// A letter typed (printable ASCII only, up to [`LINE_MAX`]).
pub fn type_char(ch: char) {
    if !(ch.is_ascii_graphic() || ch == ' ') {
        return;
    }
    let done = with(|c| match c.typing.as_mut() {
        Some(t) if t.len() < LINE_MAX => {
            t.push(ch);
            true
        }
        _ => false,
    });
    if done {
        changed();
    }
}

/// The last letter typed taken off.
pub fn backspace() {
    if with(|c| c.typing.as_mut().and_then(String::pop).is_some()) {
        changed();
    }
}

/// Enter: the typed line goes out (if there's anything in it) and the typing line closes. The line sent.
pub fn submit() -> Option<String> {
    let line = with(|c| {
        let t = c.typing.take()?;
        let t = t.trim().to_string();
        if t.is_empty() {
            return None;
        }
        c.outbox.push(t.clone());
        Some(t)
    });
    changed();
    line
}

/// The lines this player has said since last asked (for the trainer to send).
pub fn take_outbox() -> Vec<String> {
    with(|c| std::mem::take(&mut c.outbox))
}

/// A number that changes with every change (for the overlay to know when to draw again).
pub fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// What to show now: the last `max` lines (all of them while typing, else only those said in the last
/// [`SHOWN_FOR`]) and the typing line, if open.
pub fn view(max: usize) -> (Vec<Line>, Option<String>) {
    with(|c| {
        let typing = c.typing.clone();
        let now = Instant::now();
        let recent: Vec<Line> =
            c.lines.iter().filter(|l| typing.is_some() || now.duration_since(l.at) < SHOWN_FOR).cloned().collect();
        let skip = recent.len().saturating_sub(max);
        (recent.into_iter().skip(skip).collect(), typing)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test: the chat is one shared state.
    #[test]
    fn typing_sending_and_showing_lines() {
        set_enabled(false);
        assert!(!open(), "closed while chat is off");
        set_enabled(true);
        assert!(open());
        for ch in "hi there\u{7}".chars() {
            type_char(ch);
        }
        assert_eq!(typing().as_deref(), Some("hi there"));
        backspace();
        assert_eq!(submit().as_deref(), Some("hi ther"));
        assert!(!is_typing());
        assert_eq!(take_outbox(), vec!["hi ther".to_string()]);
        assert!(take_outbox().is_empty());
        // Nothing typed: nothing sent.
        open();
        type_char(' ');
        assert_eq!(submit(), None);
        // Lines: the newest last, at most `max`, cut to the limit.
        for n in 0..8 {
            push("Ann", &format!("line {n}"), false);
        }
        push("Bo", &"x".repeat(500), false);
        let (lines, typing) = view(5);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[4].text.len(), LINE_MAX);
        assert_eq!(lines[0].text, "line 4");
        assert_eq!(typing, None);
        // Long-past lines aren't shown unless typing.
        with(|c| c.lines.iter_mut().for_each(|l| l.at -= SHOWN_FOR * 2));
        assert!(view(5).0.is_empty());
        open();
        assert_eq!(view(5).0.len(), 5);
        set_enabled(false);
        assert!(!is_typing());
    }
}
