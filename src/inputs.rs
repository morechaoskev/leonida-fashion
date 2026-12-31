//! What the player does with a controller and with the keys the menu leaves alone: moving its camera, going from tab to
//! tab, choosing a color, beginning a search. And which of the two they use, for the names of the buttons.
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
/// How far a trigger is pulled to count as pressed, and how far it comes back until it isn't.
const TRIGGER_ON: f32 = 0.50;
const TRIGGER_OFF: f32 = 0.35;
/// A trigger that stays pulled goes on after this long, and then this often.
const REPEAT_FIRST_MS: u64 = 450;
const REPEAT_MS: u64 = 140;
/// How long an empty pad slot is left alone, and a GameInput that has nothing.
const EMPTY_MS: u64 = 2_000;
const NO_PAD_MS: u64 = 30_000;
/// The keys that count here. Windows is asked for each, so for no others.
const KEYS: [Key; 23] = [
    Key::Ctrl,
    Key::Shift,
    Key::Left,
    Key::Right,
    Key::Up,
    Key::Down,
    Key::Numpad7,
    Key::Numpad9,
    Key::BracketLeft,
    Key::BracketRight,
    Key::Home,
    Key::End,
    Key::Tab,
    Key::Insert,
    Key::Delete,
    Key::Slash,
    Key::NumpadDivide,
    Key::W,
    Key::A,
    Key::S,
    Key::D,
    Key::F,
    Key::Alt,
];
/// The keys that turn the camera. What seems to come from a pad this soon after one of them doesn't
/// move the selection: the game can take keys for buttons of a pad too, a moment later.
const TURNING: [Key; 4] = [Key::Numpad7, Key::Numpad9, Key::BracketLeft, Key::BracketRight];
const TURNING_MS: u64 = 120;
/// Letters for the search that VODKA takes for the left stick too. It lets go of the stick a moment
/// after the key, and by then VIper counts it: "dress" went to another section with its first letter.
const LETTERS: [Key; 4] = [Key::W, Key::A, Key::S, Key::D];
const LETTER_MS: u64 = 250;
/// The keys that move the selection, whatever was typed before.
const MOVING: [Key; 8] = [Key::Left, Key::Right, Key::Up, Key::Down, Key::Numpad4, Key::Numpad6, Key::Numpad8, Key::Numpad2];
/// The triggers of one of the game's pads.
const TRIGGERS: usize = 0x48;
/// The buttons of a pad, as Windows counts them.
const CROSS: u16 = 0x000F;
const FRONT_LEFT: u16 = 0x0100;
const FRONT_RIGHT: u16 = 0x0200;
pub const BUTTON_R3: u16 = 0x0080;
pub const BUTTON_X: u16 = 0x4000;
pub const BUTTON_Y: u16 = 0x8000;
/// How long the selection may still come from LB or RB after they are let go.
const FRONT_MS: u64 = 250;
/// A pad counts as used if no key was down for this long.
const QUIET_MS: u64 = 250;
/// The keys of a keyboard, as Windows counts them; those between are buttons of a pad.
const KEYBOARD: [core::ops::RangeInclusive<i32>; 2] = [0x08..=0xC2, 0xDB..=0xFE];

/// What the player uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    Keyboard,
    Xbox,
    PlayStation,
}

/// What the player does now; the numbers of the camera go from -1 to 1.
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
    /// To the tab on the left (−1) or on the right (1).
    pub tab: i8,
    /// To the color before (−1) or after (1), with the triggers.
    pub side: i8,
    /// The keys that begin a search: `/`, and Ctrl with F.
    pub slash: bool,
    pub find: bool,
    /// The buttons of a pad that were pressed just now.
    pub pad: u16,
}

/// The sticks, the triggers and the buttons of one pad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reading {
    x: f32,
    y: f32,
    left: f32,
    right: f32,
    /// How far the left stick is moved, whichever way.
    walk: f32,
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
            walk: self.walk.max(o.walk),
            buttons: self.buttons | o.buttons,
        }
    }

    /// Without what a stick does by itself.
    fn rested(self) -> Reading {
        Reading { x: past(self.x, STICK_REST), y: past(self.y, STICK_REST), walk: past(self.walk, STICK_REST), ..self }
    }

    fn is_used(self) -> bool {
        let r = self.rested();
        r.buttons != 0 || r.x != 0.0 || r.y != 0.0 || r.walk != 0.0 || r.left.max(r.right) > TRIGGER_OFF
    }
}

/// Something that stays pressed and goes on after a while.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Repeat {
    way: i8,
    next: u64,
    /// It was pressed before the menu opened: it doesn't count until it is let go.
    old: bool,
}

impl Repeat {
    /// `way`: -1, 0 for nothing or 1. Returns the step to make now.
    fn step(&mut self, now: u64, way: i8) -> i8 {
        if way == 0 {
            *self = Repeat::default();
            return 0;
        }
        if self.old {
            return 0;
        }
        if way != self.way {
            *self = Repeat { way, next: now + REPEAT_FIRST_MS, old: false };
            return way;
        }
        if now < self.next {
            return 0;
        }
        self.next = now + REPEAT_MS;
        way
    }
}

/// Which trigger is pulled, if only one is: the left is -1, the right 1.
fn pulled(left: f32, right: f32, was: i8) -> i8 {
    let on = |v: f32, held: bool| v > if held { TRIGGER_OFF } else { TRIGGER_ON };
    i8::from(on(right, was > 0)) - i8::from(on(left, was < 0))
}

/// What the player uses if a pad is `used` now, or a key was down a moment ago (`keyed`).
fn device(last: Device, used: bool, keyed: bool, xbox: bool) -> Device {
    match (keyed, used, xbox) {
        (true, ..) => Device::Keyboard,
        (_, true, true) => Device::Xbox,
        (_, true, false) => Device::PlayStation,
        _ => last,
    }
}

/// Whether a step of the selection comes from LB or RB that are down or were at `fronted`, and nothing else moves it.
fn is_front(now: u64, fronted: u64, moving: bool) -> bool {
    fronted != 0 && now < fronted + FRONT_MS && (!moving || now == fronted)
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
                walk: number(at::PAD_DEVICE_STICKS).abs().max(number(at::PAD_DEVICE_STICKS + 4).abs()),
                buttons: pad::device_to_xinput(((pad + at::PAD_DEVICE_BUTTONS) as *const u32).read_volatile()),
            }
        };
        out = out.with(read);
    }
    out
}

/// How many keys count once when they are pressed.
const PRESSES: usize = 7;

#[derive(Default)]
pub struct Inputs {
    /// What was down last time, so that a press counts once.
    held: [bool; PRESSES],
    buttons: u16,
    trigger: Repeat,
    /// When an empty slot is looked at again.
    slots: [u64; 4],
    gameinput: u64,
    /// When one of [`TURNING`] was down last.
    turned: u64,
    /// When one of [`LETTERS`] was down last.
    typed: u64,
    /// When LB or RB was down last.
    fronted: u64,
    device: Device,
    /// When a key was down last, as far as it was looked at.
    keyed: u64,
    /// Whether Windows knows one of the pads: then it is an Xbox one, or does as if.
    is_xbox: bool,
}

impl Inputs {
    /// Starts anew: what is down when the menu opens doesn't count as pressed.
    pub fn reset(&mut self) {
        self.held = [true; PRESSES];
        self.buttons = u16::MAX;
        self.trigger = Repeat { old: true, ..Default::default() };
    }

    /// What the player used last.
    pub fn device(&self) -> Device {
        self.device
    }

    fn xinput(&mut self, now: u64) -> Reading {
        let mut out = Reading::default();
        if win32::focused_window().is_none() {
            return out;
        }
        self.is_xbox = false;
        for (i, next) in self.slots.iter_mut().enumerate() {
            if now < *next {
                continue;
            }
            let Some(s) = win32::xinput_get_state(i as u32) else {
                *next = now + EMPTY_MS;
                // Asking for one that isn't there takes long on some PCs: the others are next.
                break;
            };
            self.is_xbox = true;
            let (p, stick) = (s.gamepad, |v: i16| f32::from(v) / 32_767.0);
            let trigger = |v: u8| f32::from(v) / 255.0;
            out = out.with(Reading {
                x: stick(p.thumb_rx),
                y: stick(p.thumb_ry),
                left: trigger(p.left_trigger),
                right: trigger(p.right_trigger),
                walk: stick(p.thumb_lx).abs().max(stick(p.thumb_ly).abs()),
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
        Reading {
            x: p.right_x,
            y: p.right_y,
            left: p.left_trigger,
            right: p.right_trigger,
            walk: p.left_x.abs().max(p.left_y.abs()),
            buttons: pad::gameinput_to_xinput(p.buttons),
        }
    }

    /// Whatever is pressed on a pad now. The game sees some keys as a pad too, so with `keys` it isn't asked.
    fn pads(&mut self, now: u64, keys: bool) -> Reading {
        let pad = self.xinput(now).with(self.gameinput(now));
        if keys { pad } else { pad.with(game_pads()) }.rested()
    }

    /// Notices what the player uses. The keys are only looked at when a pad was used last or is used now.
    fn notice(&mut self, now: u64, pad: Reading) {
        let used = pad.is_used();
        if !used && self.device == Device::Keyboard || win32::focused_window().is_none() {
            return;
        }
        if KEYBOARD.into_iter().flatten().any(win32::async_key_down) {
            self.keyed = now;
        }
        self.device = device(self.device, used, now.saturating_sub(self.keyed) < QUIET_MS, self.is_xbox);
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
        let (ctrl, shift, alt) = (down(Key::Ctrl), down(Key::Shift), down(Key::Alt));
        let arrows = [Key::Left, Key::Right, Key::Up, Key::Down].map(down);
        let turn = axis(down(Key::Numpad9) || down(Key::BracketRight), down(Key::Numpad7) || down(Key::BracketLeft));
        let up = axis(ctrl && arrows[2], ctrl && arrows[3]);
        let zoom = axis(down(Key::Home), down(Key::End));

        // The game sees some keys as a pad too; they must not do anything a second time.
        let pad = self.pads(now, turn != 0.0 || up != 0.0 || zoom != 0.0 || arrows.contains(&true) || letter);
        self.notice(now, pad);
        let new_buttons = pad.buttons & !self.buttons;
        self.buttons = pad.buttons;
        if pad.buttons & (FRONT_LEFT | FRONT_RIGHT) != 0 {
            self.fronted = now;
        }
        let side = self.trigger.step(now, pulled(pad.left, pad.right, self.trigger.way));

        let is = [
            down(Key::Tab) && !alt,
            down(Key::Insert),
            down(Key::Delete),
            (down(Key::Slash) || down(Key::NumpadDivide)) && !shift,
            down(Key::F) && ctrl,
            arrows[0] && ctrl,
            arrows[1] && ctrl,
        ];
        let new: [bool; PRESSES] = core::array::from_fn(|i| is[i] && !self.held[i]);
        self.held = is;
        let front = |button| new_buttons & button != 0;
        Moves {
            turn: stronger(turn, pad.x),
            up,
            zoom: stronger(zoom, pad.y),
            next: new[0] && !shift,
            previous: new[0] && shift,
            flip: new[1],
            take_off: new[2],
            tab: i8::from(new[6] || front(FRONT_RIGHT)) - i8::from(new[5] || front(FRONT_LEFT)),
            side,
            slash: new[3],
            find: new[4],
            pad: new_buttons,
        }
    }

    /// Whether the keys move the camera instead of the menu now, or go to another tab: with Ctrl, the arrows do.
    pub fn steering(&self) -> bool {
        sys::now_ms() < self.turned + TURNING_MS || !held(&[Key::Ctrl, TURNING[0], TURNING[1], TURNING[2], TURNING[3]]).is_empty()
    }

    /// Whether the arrows choose the color now.
    pub fn is_shifted(&self) -> bool {
        !held(&[Key::Shift]).is_empty()
    }

    /// Whether what is typed now is a shortcut.
    pub fn is_with_ctrl(&self) -> bool {
        !held(&[Key::Ctrl]).is_empty()
    }

    /// Whether a whole page of the list is turned now.
    pub fn is_paging(&self) -> bool {
        !held(&[Key::PageUp, Key::PageDown]).is_empty()
    }

    /// Whether what moves the selection now is LB or RB: VIper turns pages with them, but here they change the tab.
    pub fn is_fronting(&mut self) -> bool {
        if self.is_paging() {
            return false;
        }
        let (now, moving) = (sys::now_ms(), !held(&MOVING).is_empty());
        let pad = self.pads(now, moving || !held(&LETTERS).is_empty());
        if pad.buttons & (FRONT_LEFT | FRONT_RIGHT) != 0 {
            self.fronted = now;
        }
        is_front(now, self.fronted, moving || pad.buttons & CROSS != 0 || pad.walk != 0.0)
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
        let a = Reading { x: 0.5, y: -0.9, left: 0.2, right: 0.0, walk: 0.3, buttons: BUTTON_X };
        let b = Reading { x: -0.7, y: 0.4, left: 0.1, right: 1.0, walk: 0.0, buttons: BUTTON_Y };
        assert_eq!(a.with(b), Reading { x: -0.7, y: -0.9, left: 0.2, right: 1.0, walk: 0.3, buttons: BUTTON_X | BUTTON_Y });
        assert_eq!(a.with(a), a);
        assert!(a.is_used() && !Reading { x: 0.15, left: 0.1, ..Default::default() }.is_used());
    }

    #[test]
    fn a_trigger_goes_on_after_a_while() {
        let mut t = Repeat { old: true, ..Default::default() };
        // Held since before the menu opened.
        assert_eq!((t.step(0, 1), t.step(900, 1), t.step(910, 0)), (0, 0, 0));
        assert_eq!((t.step(1_000, 1), t.step(1_200, 1), t.step(1_450, 1), t.step(1_500, 1), t.step(1_590, 1)), (1, 0, 1, 0, 1));
        assert_eq!((t.step(1_600, -1), t.step(1_610, 0), t.step(1_620, -1)), (-1, 0, -1));
        // It has to come back some way before it can be pulled again.
        assert_eq!((pulled(0.0, 0.45, 0), pulled(0.0, 0.45, 1), pulled(0.3, 0.0, -1), pulled(0.6, 0.0, 0)), (0, 1, 0, -1));
        assert_eq!(pulled(0.9, 0.9, 0), 0);
    }

    #[test]
    fn the_buttons_are_those_of_what_was_used_last() {
        use Device::{Keyboard, PlayStation, Xbox};
        assert_eq!((device(Keyboard, true, false, true), device(Keyboard, true, false, false)), (Xbox, PlayStation));
        assert_eq!((device(Xbox, false, true, true), device(Xbox, true, true, true)), (Keyboard, Keyboard));
        assert_eq!((device(PlayStation, false, false, true), device(Keyboard, false, false, true)), (PlayStation, Keyboard));
    }

    #[test]
    fn the_buttons_at_the_front_do_not_move_the_selection() {
        assert!(is_front(5_000, 5_000, true) && is_front(5_100, 5_000, false));
        assert!(!is_front(5_100, 5_000, true) && !is_front(5_300, 5_000, false) && !is_front(100, 0, false));
    }
}
