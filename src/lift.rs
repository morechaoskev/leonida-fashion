//! A man's face at the height of a woman's, and the other way round.
//!
//! A head is made for the bones of one body. Jason's sits about ten centimetres higher than Lucia's, so a
//! man's head on her would float above her neck and a woman's would sink into his. A model keeps its points
//! as small whole numbers, counted from a corner that is written at the start of its block. This moves that
//! corner up or down in every version of the head there is (near and far), tells the graphics card
//! ([`gpu`]), and puts it back when the face goes.
//!
//! Everybody with this head shares the model, so whoever it is from has it too high or too low as well.
//!
//! Where the block is and how it starts is from VIper and from Modmee's Character Editor (GPL-3.0,
//! https://github.com/Modmee/modmee-character-editor), and so is [`HIGHER`].

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::outfit_drawables::Mem;
use viper_rt::layout::game::{self as cmd, native_mesh as nm};
use viper_rt::link::game_addr;

use crate::{catalog, fast, gpu};

/// How much higher the eyes of Jason's head are than those of Lucia's, in metres.
pub const HIGHER: f32 = 0.1016;

/// How a block of points starts, how long that part is, and how many numbers it has.
const BLOCK: u32 = 0x4042;
const HEAD: usize = WORDS * 4;
const WORDS: usize = 32;
/// The numbers in it: the corner everything is counted from, which way up it is, and how long a step is.
const CORNER: usize = 24;
const WAY_UP: usize = 27;
const STEP: usize = 28;
/// The corner of a head is this high above the middle of the body.
const HEIGHT: core::ops::Range<f32> = 0.1..2.5;
/// It is never this far to the side or to the front.
const ASIDE: f32 = 0.1;
/// Versions for the distance, and the most models and shapes in one.
const VERSIONS: usize = 4;
const MOST: usize = 64;

/// A block that was moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moved {
    head: u32,
    /// Where the block is, and what it started with.
    at: usize,
    was: [u32; WORDS],
    /// The number that was changed, and what it is now.
    word: usize,
    now: u32,
}

impl Moved {
    /// The start of the block with the corner this many metres higher. `None` if it is not that of a head.
    fn of(head: u32, at: usize, was: [u32; WORDS], up: f32) -> Option<Moved> {
        let number = |i: usize| Some(f32::from_bits(was[i])).filter(|n| n.is_finite());
        let word = CORNER
            + match was[WAY_UP] {
                0 | 1 => 0,
                2 => 2,
                _ => return None,
            };
        let is_fine = (CORNER..CORNER + 3).all(|i| match number(i) {
            Some(n) if i == word => HEIGHT.contains(&n),
            Some(n) => n < ASIDE,
            None => false,
        });
        let has_steps = (STEP..STEP + 3).all(|i| number(i).is_some_and(|n| n > 0.0 && n <= 1.0));
        if was[0] != BLOCK || !is_fine || !has_steps {
            return None;
        }
        Some(Moved { head, at, was, word, now: (f32::from_bits(was[word]) + up).to_bits() })
    }

    /// Whether a block that starts with this is still the one that was moved.
    fn is_in(&self, now: &[u32; WORDS]) -> bool {
        (0..WORDS).all(|i| now[i] == if i == self.word { self.now } else { self.was[i] })
    }
}

/// A head and how many metres it goes up. `body`: the address of whoever wears it.
#[derive(Clone, Copy)]
pub struct Want {
    pub body: usize,
    pub head: u32,
    pub up: f32,
}

#[derive(Default)]
struct State {
    moved: Vec<Moved>,
    /// The heads that turned out not to be movable, so that this is said once.
    stuck: Vec<u32>,
    /// Whether the card was told of a change before.
    is_tried: bool,
}

/// Clones share one state.
#[derive(Clone, Default)]
pub struct Lift(Rc<RefCell<State>>);

/// The start of a block.
fn start<M: Mem>(m: &M, at: usize) -> Option<[u32; WORDS]> {
    let bytes: [u8; HEAD] = m.bytes(at)?;
    let mut words = [0; WORDS];
    for (w, b) in words.iter_mut().zip(bytes.chunks_exact(4)) {
        *w = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    }
    Some(words)
}

/// The blocks of points of a drawable, in all its versions.
fn blocks_in<M: Mem>(m: &M, drawable: usize, found: &mut Vec<usize>) {
    let list = |at: usize, first: usize, count: usize| -> Vec<usize> {
        let (first, n) = (m.ptr(at + first), m.u16(at + count).map_or(0, |n| (n as usize).min(MOST)));
        first.map(|first| (0..n).filter_map(|i| m.ptr(first + i * 8)).collect()).unwrap_or_default()
    };
    for version in (0..VERSIONS).filter_map(|i| m.ptr(drawable + nm::DRAWABLE_LODS + i * 8)) {
        for model in list(version, nm::LOD_MODELS, nm::LOD_COUNT) {
            for shape in list(model, nm::MODEL_GEOMS, nm::MODEL_GEOM_COUNT) {
                let at = m.ptr(shape + nm::GEOM_VB).and_then(|points| m.ptr(points + nm::VB_GPU_ADDR));
                found.extend(at.filter(|at| at % 16 == 0 && !found.contains(at)));
            }
        }
    }
}

impl Lift {
    /// Whether nothing is moved.
    pub fn is_idle(&self) -> bool {
        self.0.borrow().moved.is_empty()
    }

    /// Moves what is wanted, and puts back what isn't any more. `first` runs before the card is told of a
    /// change for the first time. Returns a head that can't be moved, once.
    pub fn tick(&self, wants: &[Want], first: impl Fn()) -> Option<u32> {
        if wants.is_empty() && self.is_idle() {
            return None;
        }
        let m = catalog::Reader::default();
        let write = |b: &Moved, from: u32, to: u32| {
            if !core::mem::replace(&mut self.0.borrow_mut().is_tried, true) {
                first();
            }
            write(b, from, to)
        };
        let old = core::mem::take(&mut self.0.borrow_mut().moved);
        let mut moved: Vec<Moved> = Vec::new();
        // One that isn't ours any more is gone, or something else is there now.
        for b in old.into_iter().filter(|b| start(&m, b.at).is_some_and(|s| b.is_in(&s))) {
            // A head stays where it is as long as somebody has it, also while the game loads it again.
            let want = wants.iter().find(|w| w.head == b.head && w.up != 0.0);
            match want.and_then(|w| Moved::of(b.head, b.at, b.was, w.up)) {
                Some(new) if new.now == b.now => moved.push(b),
                Some(new) => moved.push(if write(&b, b.now, new.now) { new } else { b }),
                None => {
                    write(&b, b.now, b.was[b.word]);
                }
            }
        }
        let mut stuck = None;
        for w in wants.iter().filter(|w| w.up != 0.0) {
            let mut points = Vec::new();
            for d in fast::drawables_of(&m, w.body, w.head, game_addr(cmd::DWD_STORE)) {
                blocks_in(&m, d, &mut points);
            }
            let blocks: Vec<(usize, [u32; WORDS])> = points.iter().filter_map(|at| block(&m, *at)).collect();
            for (at, was) in &blocks {
                if moved.iter().any(|b| b.at == *at) {
                    continue;
                }
                let Some(new) = Moved::of(w.head, *at, *was, w.up) else { continue };
                if write(&new, was[new.word], new.now) {
                    let [from, to] = [was[new.word], new.now].map(f32::from_bits);
                    viper::log!("the head {:08X} goes from {from:.3} to {to:.3} m, at {at:X}", w.head);
                    moved.push(new);
                }
            }
            let is_new = !points.is_empty() && !moved.iter().any(|b| b.head == w.head) && !self.0.borrow().stuck.contains(&w.head);
            if is_new {
                self.0.borrow_mut().stuck.push(w.head);
                stuck = Some(w.head);
                viper::log!("the head {:08X} can't be moved: {} blocks of points, {} of them known", w.head, points.len(), blocks.len());
                for at in points.iter().take(4) {
                    viper::log!("  at {at:X}: {:08X?}", start(&m, *at).unwrap_or_default());
                }
            }
        }
        self.0.borrow_mut().moved = moved;
        stuck
    }

    /// Puts everything back.
    pub fn stop(&self) {
        self.tick(&[], || {});
    }
}

/// Where a block starts, and its start. The game keeps the address of that or of the first point.
fn block<M: Mem>(m: &M, at: usize) -> Option<(usize, [u32; WORDS])> {
    [at, at.saturating_sub(HEAD)].into_iter().find_map(|at| start(m, at).filter(|s| s[0] == BLOCK).map(|s| (at, s)))
}

/// Changes the number of a block, and lets the card know.
fn write(b: &Moved, from: u32, to: u32) -> bool {
    let at = b.at + b.word * 4;
    if !catalog::set_number(at, from, to) {
        return false;
    }
    if gpu::refresh(b.at, HEAD) {
        return true;
    }
    // Half a change is worse than none.
    catalog::set_number(at, to, from);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use std::collections::HashMap;

    /// Memory of eight bytes each, by their address.
    #[derive(Default)]
    struct Fake(HashMap<usize, u8>);

    impl Fake {
        fn put(&mut self, at: usize, bytes: &[u8]) {
            self.0.extend(bytes.iter().enumerate().map(|(i, b)| (at + i, *b)));
        }
    }

    impl Mem for Fake {
        fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
            let mut out = [0; N];
            for (i, b) in out.iter_mut().enumerate() {
                *b = *self.0.get(&(at + i))?;
            }
            Some(out)
        }
    }

    fn head(way_up: u32, corner: [f32; 3]) -> [u32; WORDS] {
        let mut w = [0; WORDS];
        w[0] = BLOCK;
        w[WAY_UP] = way_up;
        for i in 0..3 {
            w[CORNER + i] = corner[i].to_bits();
            w[STEP + i] = 0.00002f32.to_bits();
        }
        w
    }

    #[test]
    fn only_the_height_of_a_head_changes() {
        // Heads of the story, and the other way up.
        for (way_up, corner, word) in [(0, [0.42, -0.12, -0.088], 24), (1, [0.42, -0.09, -0.12], 24), (2, [-0.088, -0.12, 0.42], 26)] {
            let was = head(way_up, corner);
            let b = Moved::of(1, 0x1000, was, -HIGHER).unwrap();
            assert_eq!((b.head, b.at, b.word), (1, 0x1000, word));
            assert!((f32::from_bits(b.now) - 0.3184).abs() < 1e-6);
            let mut now = was;
            assert!(!b.is_in(&now));
            now[b.word] = b.now;
            assert!(b.is_in(&now));
            now[3] = 1;
            assert!(!b.is_in(&now));
        }
    }

    #[test]
    fn nothing_else_is_taken_for_a_head() {
        assert_eq!(Moved::of(1, 0, head(3, [0.42, -0.12, -0.088]), 0.1), None);
        // Shoes, a hat somewhere else, and numbers that are none.
        assert_eq!(Moved::of(1, 0, head(0, [-0.9, -0.12, -0.088]), 0.1), None);
        assert_eq!(Moved::of(1, 0, head(0, [0.42, 0.3, -0.088]), 0.1), None);
        assert_eq!(Moved::of(1, 0, head(0, [f32::NAN, -0.12, -0.088]), 0.1), None);
        let mut other = head(0, [0.42, -0.12, -0.088]);
        other[0] = 0x4043;
        assert_eq!(Moved::of(1, 0, other, 0.1), None);
        let mut other = head(0, [0.42, -0.12, -0.088]);
        other[STEP] = 0;
        assert_eq!(Moved::of(1, 0, other, 0.1), None);
    }

    #[test]
    fn every_version_of_a_drawable_is_found_once() {
        let mut m = Fake::default();
        let list = |m: &mut Fake, at: usize, first: usize, count: usize, items: &[usize]| {
            let array = at + 0x800;
            m.put(at + first, &array.to_le_bytes());
            m.put(at + count, &(items.len() as u16).to_le_bytes());
            for (i, item) in items.iter().enumerate() {
                m.put(array + i * 8, &item.to_le_bytes());
            }
        };
        const D: usize = 0x10_0000;
        // Two versions, one of them with two models; two shapes have the same points.
        m.put(D + nm::DRAWABLE_LODS, &0x11_0000usize.to_le_bytes());
        m.put(D + nm::DRAWABLE_LODS + 8, &0x12_0000usize.to_le_bytes());
        m.put(D + nm::DRAWABLE_LODS + 16, &0usize.to_le_bytes());
        list(&mut m, 0x11_0000, nm::LOD_MODELS, nm::LOD_COUNT, &[0x13_0000, 0x14_0000]);
        list(&mut m, 0x12_0000, nm::LOD_MODELS, nm::LOD_COUNT, &[0x15_0000]);
        for (model, shape, points, block) in [
            (0x13_0000usize, 0x23_0000usize, 0x33_0000usize, 0x40_0000usize),
            (0x14_0000, 0x24_0000, 0x34_0000, 0x40_0000),
            (0x15_0000, 0x25_0000, 0x35_0000, 0x41_0000),
        ] {
            list(&mut m, model, nm::MODEL_GEOMS, nm::MODEL_GEOM_COUNT, &[shape]);
            m.put(shape + nm::GEOM_VB, &points.to_le_bytes());
            m.put(points + nm::VB_GPU_ADDR, &block.to_le_bytes());
        }
        let mut found = Vec::new();
        blocks_in(&m, D, &mut found);
        assert_eq!(found, vec![0x40_0000, 0x41_0000]);
        blocks_in(&m, 0x99_0000, &mut found);
        assert_eq!(found.len(), 2);
        let words = head(0, [0.42, -0.12, -0.088]);
        for (i, w) in words.iter().enumerate() {
            m.put(0x40_0000 + i * 4, &w.to_le_bytes());
        }
        // The address of the first point leads there too.
        assert_eq!(block(&m, 0x40_0000), Some((0x40_0000, words)));
        assert_eq!(block(&m, 0x40_0080), Some((0x40_0000, words)));
        assert_eq!(block(&m, 0x41_0000), None);
    }
}
