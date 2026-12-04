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

#[cfg(test)]
mod tests {
    use super::*;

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
