//! What the mod has to say. The game shows messages at the top left, where the open menu covers them,
//! so the menu shows them itself.

use alloc::string::String;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering::*};

/// How long a message stays, in milliseconds.
const SHOWN_MS: u64 = 8_000;

struct Notice {
    text: String,
    until: u64,
}

/// The message the open menu shows. Only the mod's own thread uses it, one function at a time.
struct Board {
    /// The menu is open and draws itself.
    is_up: AtomicBool,
    is_busy: AtomicBool,
    now: UnsafeCell<Option<Notice>>,
}

// SAFETY: `now` is only reached through `with`, which lets nobody in twice.
unsafe impl Sync for Board {}

static BOARD: Board = Board { is_up: AtomicBool::new(false), is_busy: AtomicBool::new(false), now: UnsafeCell::new(None) };

impl Board {
    fn with<R>(&self, f: impl FnOnce(&mut Option<Notice>) -> R) -> Option<R> {
        if self.is_busy.swap(true, Acquire) {
            return None;
        }
        // SAFETY: `is_busy` was off and is ours now.
        let done = f(unsafe { &mut *self.now.get() });
        self.is_busy.store(false, Release);
        Some(done)
    }

    fn put(&self, text: &str, now: u64) -> bool {
        self.is_up.load(Acquire) && self.with(|n| *n = Some(Notice { text: text.into(), until: now + SHOWN_MS })).is_some()
    }

    fn text(&self, now: u64) -> Option<String> {
        self.with(|n| n.take_if(|n| now >= n.until).map_or_else(|| n.as_ref().map(|n| n.text.clone()), |_| None)).flatten()
    }

    fn set_up(&self, on: bool) {
        self.is_up.store(on, Release);
        if !on {
            self.with(|n| *n = None);
        }
    }
}

/// Whether the menu that is open shows messages from now on.
pub fn set_up(on: bool) {
    BOARD.set_up(on);
}

/// Has the menu show a message. `false`: it can't now.
pub fn put(text: &str, now: u64) -> bool {
    BOARD.put(text, now)
}

/// The message to show now.
pub fn text(now: u64) -> Option<String> {
    BOARD.text(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_shown_for_a_while_by_an_open_menu() {
        let b = Board { is_up: AtomicBool::new(false), is_busy: AtomicBool::new(false), now: UnsafeCell::new(None) };
        assert!(!b.put("It is closed.", 0) && b.text(0).is_none());
        b.set_up(true);
        assert!(b.put("One.", 1_000) && b.put("Two.", 2_000));
        assert_eq!(b.text(2_000).as_deref(), Some("Two."));
        assert_eq!(b.text(2_000 + SHOWN_MS - 1).as_deref(), Some("Two."));
        assert!(b.text(2_000 + SHOWN_MS).is_none() && b.text(2_100).is_none(), "gone for good");
        b.put("Three.", 3_000);
        b.set_up(false);
        b.set_up(true);
        assert!(b.text(3_001).is_none(), "not after the menu was closed");
    }
}
