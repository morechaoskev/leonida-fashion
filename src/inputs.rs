//! What moves the menu's camera: keys the menu leaves alone, the right stick and the triggers.
//!
//! VIper switches the game's own controls off while a menu is open, so the pad is read where the
//! game and Windows keep it. The strongest answer counts: adding them up would move twice as fast
//! when two of them see the same pad.

use alloc::vec::Vec;

use viper::{Game, Key};
use viper_rt::keys::{self, KeyState};
use viper_rt::layout::game as at;
use viper_rt::{link, pad, sys, win32};

/// How far a stick and a trigger move before they count.
const STICK_REST: f32 = 0.20;
const TRIGGER_REST: f32 = 0.08;
/// How long an empty pad slot is left alone, and a GameInput that has nothing.
const EMPTY_MS: u64 = 2_000;
const NO_PAD_MS: u64 = 30_000;
/// The keys that count here. Windows is asked for each, so for no others.
const KEYS: [Key; 17] = [
    Key::Ctrl,
    Key::Shift,
    Key::Left,
    Key::Right,
    Key::Up,
    Key::Down,
    Key::Numpad7,
    Key::Numpad9,
    Key::Home,
    Key::End,
    Key::Tab,
    Key::Insert,
    Key::Delete,
    Key::W,
    Key::A,
    Key::S,
    Key::D,
];
/// The keys that turn the camera. What seems to come from a pad this soon after one of them doesn't
/// move the selection: the game can take keys for buttons of a pad too, a moment later.
const TURNING: [Key; 2] = [Key::Numpad7, Key::Numpad9];
const TURNING_MS: u64 = 120;
/// Letters for the search that VODKA takes for the left stick too. It lets go of the stick a moment
/// after the key, and by then VIper counts it: "dress" went to another section with its first letter.
const LETTERS: [Key; 4] = [Key::W, Key::A, Key::S, Key::D];
const LETTER_MS: u64 = 250;
/// The keys that move the selection, whatever was typed before.
const MOVING: [Key; 8] = [Key::Left, Key::Right, Key::Up, Key::Down, Key::Numpad4, Key::Numpad6, Key::Numpad8, Key::Numpad2];
/// The triggers of one of the game's pads.
const TRIGGERS: usize = 0x48;
const BUTTON_X: u16 = 0x4000;
const BUTTON_Y: u16 = 0x8000;

/// What the player does with the camera now; the numbers go from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moves {
    /// Above 0: the character's face turns to the right of the screen.
    pub turn: f32,
    pub up: f32,
    /// Above 0: closer.
    pub zoom: f32,
    /// Pressed just now: the next part of the body or the one before, the other side, and taking
    /// the highlighted piece off.
    pub next: bool,
    pub previous: bool,
    pub flip: bool,
    pub take_off: bool,
}

/// The right stick, the triggers and the buttons of one pad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reading {
    x: f32,
    y: f32,
    left: f32,
    right: f32,
    buttons: u16,
}

/// Which of these keys are down, as VIper sees it: from Windows while the game has the keyboard.
fn held(keys: &[Key]) -> Vec<Key> {
    let table = win32::focused_window().is_none().then(keys::read_game_keyboard);
    let down = |k: &&Key| table.as_ref().map_or_else(|| win32::async_key_down(k.vk().into()), |t| t.is_down(**k));
    keys.iter().filter(down).copied().collect()
}

/// Whether a step of the selection comes from a letter that is down or was at `typed`.
fn is_letter(now: u64, typed: u64, letter: bool, moving: bool) -> bool {
    (letter || now < typed + LETTER_MS) && !moving
}

/// Nothing within `rest`, then evenly up to 1.
fn past(v: f32, rest: f32) -> f32 {
    if !v.is_finite() || v.abs() <= rest {
        return 0.0;
    }
    ((v.abs() - rest) / (1.0 - rest)).min(1.0) * v.signum()
}

fn stronger(a: f32, b: f32) -> f32 {
    if b.abs() > a.abs() {
        b
    } else {
        a
    }
}

impl Reading {
    fn with(self, o: Reading) -> Reading {
        Reading {
            x: stronger(self.x, o.x),
            y: stronger(self.y, o.y),
            left: self.left.max(o.left),
            right: self.right.max(o.right),
            buttons: self.buttons | o.buttons,
        }
    }

    fn rested(self) -> Reading {
        Reading {
            x: past(self.x, STICK_REST),
            y: past(self.y, STICK_REST),
            left: past(self.left, TRIGGER_REST),
            right: past(self.right, TRIGGER_REST),
            buttons: self.buttons,
        }
    }
}

/// Reads the pads as the game itself has them.
fn game_pads() -> Reading {
    let mut out = Reading::default();
    if !link::is_linked() {
        return out;
    }
    let class = link::game_addr(at::PAD_DEVICE_VTABLE);
    for i in 0..at::PAD_DEVICE_COUNT {
        let pad = link::game_addr(at::PAD_DEVICES) + i * at::PAD_DEVICE_STRIDE;
        // SAFETY: the pads are part of the game's own data, and the class at the start says that
        // this is one of them.
        let read = unsafe {
            if (pad as *const usize).read_volatile() != class || ((pad + at::PAD_DEVICE_CONNECTED) as *const u8).read_volatile() != 1 {
                continue;
            }
            let number = |at: usize| ((pad + at) as *const f32).read_volatile();
            Reading {
                x: number(at::PAD_DEVICE_STICKS + 8),
                // The game keeps it upside down.
                y: -number(at::PAD_DEVICE_STICKS + 12),
                left: number(TRIGGERS),
                right: number(TRIGGERS + 4),
                buttons: pad::device_to_xinput(((pad + at::PAD_DEVICE_BUTTONS) as *const u32).read_volatile()),
            }
        };
        out = out.with(read);
    }
    out
}

#[derive(Default)]
pub struct Inputs {
    /// What was down last time, so that a press counts once.
    held: [bool; 4],
    /// When an empty slot is looked at again.
    slots: [u64; 4],
    gameinput: u64,
    /// When one of [`TURNING`] was down last.
    turned: u64,
    /// When one of [`LETTERS`] was down last.
    typed: u64,
}

impl Inputs {
    /// Starts anew: what is down when the menu opens doesn't count as pressed.
    pub fn reset(&mut self) {
        self.held = [true; 4];
    }

    fn xinput(&mut self, now: u64) -> Reading {
        let mut out = Reading::default();
        if win32::focused_window().is_none() {
            return out;
        }
        for (i, next) in self.slots.iter_mut().enumerate() {
            if now < *next {
                continue;
            }
            let Some(s) = win32::xinput_get_state(i as u32) else {
                *next = now + EMPTY_MS;
                // Asking for one that isn't there takes long on some PCs: the others are next.
                break;
            };
            let (p, stick) = (s.gamepad, |v: i16| f32::from(v) / 32_767.0);
            let trigger = |v: u8| f32::from(v) / 255.0;
            out = out.with(Reading {
                x: stick(p.thumb_rx),
                y: stick(p.thumb_ry),
                left: trigger(p.left_trigger),
                right: trigger(p.right_trigger),
                buttons: p.buttons,
            });
        }
        out
    }

    fn gameinput(&mut self, now: u64) -> Reading {
        if now < self.gameinput || win32::focused_window().is_none() {
            return Reading::default();
        }
        let Some(p) = pad::read_gameinput() else {
            self.gameinput = now + NO_PAD_MS;
            return Reading::default();
        };
        Reading { x: p.right_x, y: p.right_y, left: p.left_trigger, right: p.right_trigger, buttons: pad::gameinput_to_xinput(p.buttons) }
    }

    /// What the player does now.
    pub fn read(&mut self, _: &Game<'_>) -> Moves {
        let (now, k) = (sys::now_ms(), held(&KEYS));
        let down = |key| k.contains(&key);
        if TURNING.into_iter().any(down) {
            self.turned = now;
        }
        let letter = LETTERS.into_iter().any(down);
        if letter {
            self.typed = now;
        }
        let axis = |plus: bool, minus: bool| f32::from(i8::from(plus) - i8::from(minus));
        let ctrl = down(Key::Ctrl);
        let arrows = [Key::Left, Key::Right, Key::Up, Key::Down].map(down);
        let turn = axis(down(Key::Numpad9) || (ctrl && arrows[1]), down(Key::Numpad7) || (ctrl && arrows[0]));
        let up = axis(ctrl && arrows[2], ctrl && arrows[3]);
        let zoom = axis(down(Key::Home), down(Key::End));

        // The game sees some keys as a pad too; they must not move the camera a second time.
        let typing = turn != 0.0 || up != 0.0 || zoom != 0.0 || arrows.contains(&true) || letter;
        let mut pad = self.xinput(now).with(self.gameinput(now));
        if !typing {
            pad = pad.with(game_pads());
        }
        let pad = pad.rested();

        let shift = down(Key::Shift);
        let is =
            [down(Key::Tab) || pad.buttons & BUTTON_Y != 0, down(Key::Insert) || pad.buttons & BUTTON_X != 0, down(Key::Delete), shift];
        let new = |i: usize| is[i] && !self.held[i];
        let (tab, flip, take_off) = (new(0), new(1), new(2));
        self.held = is;
        Moves {
            turn: stronger(turn, pad.x),
            up: stronger(up, pad.y),
            zoom: stronger(zoom, pad.right - pad.left),
            next: tab && !shift,
            previous: tab && shift,
            flip,
            take_off,
        }
    }

    /// Whether the keys move the camera instead of the menu now: with Ctrl, the arrows do.
    pub fn steering(&self) -> bool {
        sys::now_ms() < self.turned + TURNING_MS || !held(&[Key::Ctrl, TURNING[0], TURNING[1]]).is_empty()
    }

    /// Whether what moves the selection now is only the stick that comes with a letter.
    pub fn typing(&self) -> bool {
        is_letter(sys::now_ms(), self.typed, !held(&LETTERS).is_empty(), !held(&MOVING).is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_stick_does_nothing() {
        assert_eq!(past(0.19, STICK_REST), 0.0);
        assert_eq!(past(f32::NAN, STICK_REST), 0.0);
        assert_eq!(past(-1.0, STICK_REST), -1.0);
        assert!((past(0.6, STICK_REST) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_letter_does_not_move_the_selection() {
        // While it is down and right after it, unless an arrow is down too.
        assert!(is_letter(9_000, 0, true, false) && is_letter(9_000, 8_900, false, false));
        assert!(!is_letter(9_000, 8_000, false, false) && !is_letter(9_000, 8_990, true, true));
    }

    #[test]
    fn the_strongest_pad_counts_once() {
        let a = Reading { x: 0.5, y: -0.9, left: 0.2, right: 0.0, buttons: BUTTON_X };
        let b = Reading { x: -0.7, y: 0.4, left: 0.1, right: 1.0, buttons: BUTTON_Y };
        assert_eq!(a.with(b), Reading { x: -0.7, y: -0.9, left: 0.2, right: 1.0, buttons: BUTTON_X | BUTTON_Y });
        assert_eq!(a.with(a), a);
    }
}
