//! What the game leaves out of an outfit, and how all of it stays on.
//!
//! Every kind of piece has a list of the kinds it pushes off. When the game puts an outfit
//! together, it goes from the last piece to the first, and leaves out each one that a piece it has
//! taken already pushes off: of two necklaces, only the later one stays. An entry of 0 in these
//! lists stands for nothing. So while the game puts together what the player wants on, the entries
//! in the way are 0. They are back as soon as it is done, so that everybody else stays dressed as
//! the game means it.
//!
//! The game puts all of it together anew whenever something is added, like a hat from the wheel or the
//! strap of a gun on the shoulder. So what keeps apart what somebody has on together, like a bustier and a
//! T-shirt or two necklaces, stays 0 for as long as they do.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use viper::appearance::Item;
use viper_rt::link::game_addr;

use crate::catalog;

/// `(u32* out, u32 0, u32 piece, u32 style)`: the kind a style counts as, or 0 if that is the one of
/// its piece. An open jacket is another kind than a closed one.
const KIND_OF: (u32, [u8; 23]) = (
    0x03E4_9490,
    [
        0x48, 0x83, 0xec, 0x28, 0xc7, 0x44, 0x24, 0x20, 0x74, 0xbd, 0xa5, 0xd4, 0xe8, 0x7f, 0xb2, 0xa2, 0xfc, 0x90, 0x48, 0x83, 0xc4, 0x28,
        0xc3,
    ],
);
/// `(u32 kind, set)`: puts the list of a kind into a set. All that sorts pieces out goes by this. The
/// bytes go up to the jump over an entry that is 0.
const ADD_LIST: (u32, [u8; 68]) = (
    0x0277_8000,
    [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xd6, 0xe8, 0xfa, 0x14, 0x6d, 0x01,
        0x48, 0x85, 0xc0, 0x0f, 0x84, 0x20, 0x01, 0x00, 0x00, 0x8b, 0x48, 0x04, 0x48, 0x85, 0xc9, 0x0f, 0x84, 0x14, 0x01, 0x00, 0x00, 0x48,
        0x8b, 0x58, 0x08, 0xbd, 0x20, 0x00, 0x00, 0x00, 0x4c, 0x8d, 0x34, 0x8b, 0x44, 0x8b, 0x3b, 0x45, 0x85, 0xff, 0x0f, 0x84, 0xee, 0x00,
        0x00, 0x00,
    ],
);
/// `(u32 kind) -> its record`, which shows where the lists are.
const FIND: (u32, [u8; 32]) = (
    0x03E4_9510,
    [
        0x56, 0x0f, 0xb7, 0x05, 0xe8, 0xd2, 0xd0, 0x06, 0x48, 0x85, 0xc0, 0x74, 0x50, 0x4c, 0x8b, 0x05, 0xd4, 0xd2, 0xd0, 0x06, 0x49, 0x89,
        0xc1, 0x4c, 0x89, 0xc2, 0x4d, 0x89, 0xca, 0x49, 0xd1, 0xea,
    ],
);

/// Whether this version of the game has it all where it should be.
pub fn supported() -> bool {
    catalog::code_is(KIND_OF.0, &KIND_OF.1) && catalog::code_is(ADD_LIST.0, &ADD_LIST.1) && catalog::code_is(FIND.0, &FIND.1)
}

/// The kind a piece counts as in its style; `own` is the one of the piece. Only if the game is
/// [`supported`].
pub fn kind_of(i: Item, own: u32) -> u32 {
    let mut kind = 0u32;
    // SAFETY: the function's bytes were checked (see `supported`); it looks the style up and fills in
    // our own number.
    let f: extern "C" fn(*mut u32, u32, u32, u32) -> usize = unsafe { core::mem::transmute(game_addr(KIND_OF.0)) };
    f(&mut kind, 0, i.hash, i.variant);
    if kind == 0 {
        own
    } else {
        kind
    }
}

/// An entry that is 0 for now: whose list it is in and where, and what belongs there.
struct Gap {
    kind: u32,
    at: usize,
    was: u32,
}

/// The game's lists, and what the mod took out of them.
#[derive(Default)]
pub struct Rules {
    gaps: Vec<Gap>,
}

impl Rules {
    /// What a kind pushes off when the mod leaves the lists alone.
    pub fn list(&self, kind: u32) -> Vec<u32> {
        let mut list = catalog::pushes(kind).map(|l| l.1).unwrap_or_default();
        for gap in self.gaps.iter().filter(|x| x.kind == kind) {
            if let Some(entry) = list.get_mut(gap.at).filter(|e| **e == 0) {
                *entry = gap.was;
            }
        }
        list
    }

    /// Takes what is in the way of wearing pieces of all these kinds together out of the lists.
    /// Gives how many entries that were.
    pub fn lift(&mut self, kinds: &[u32]) -> usize {
        let before = self.gaps.len();
        for kind in kinds.iter().copied().filter(|k| *k != 0).collect::<BTreeSet<u32>>() {
            // Several kinds can have the same list, so each is looked at as it is now.
            let Some((from, list)) = catalog::pushes(kind) else { continue };
            for at in in_the_way(kind, &list, kinds) {
                if catalog::set_number(from + at * 4, list[at], 0) {
                    self.gaps.push(Gap { kind, at, was: list[at] });
                }
            }
        }
        self.gaps.len() - before
    }

    /// Puts back what was taken out, but for what would cost somebody a piece the next time the game puts their
    /// clothes together. `worn` has the kinds of what each of them has on.
    pub fn keep(&mut self, worn: &[Vec<u32>]) {
        let list_of = |kind: u32| catalog::pushes(kind).map(|l| l.0);
        let is_needed = |gap: &Gap| list_of(gap.kind).is_some_and(|list| worn.iter().any(|w| parts(gap.was, w, |k| list_of(k) == Some(list))));
        let (needed, rest) = self.gaps.drain(..).partition(is_needed);
        self.gaps = rest;
        self.restore();
        self.gaps = needed;
        for gap in &self.gaps {
            // The game may have made its lists anew, with everything in them.
            if let Some((from, _)) = catalog::pushes(gap.kind).filter(|l| l.1.get(gap.at) == Some(&gap.was)) {
                catalog::set_number(from + gap.at * 4, gap.was, 0);
            }
        }
    }

    /// Puts back all that was taken out.
    pub fn restore(&mut self) {
        for gap in self.gaps.drain(..).rev() {
            // The game may have made its lists anew, with everything in them.
            if let Some((from, _)) = catalog::pushes(gap.kind).filter(|l| l.1.get(gap.at) == Some(&0)) {
                catalog::set_number(from + gap.at * 4, 0, gap.was);
            }
        }
    }

    /// Whether anything is taken out right now.
    pub fn is_lifted(&self) -> bool {
        self.count() > 0
    }

    /// How many entries are taken out right now.
    pub fn count(&self) -> usize {
        self.gaps.len()
    }
}

/// Whether the entry `was` keeps some of `worn` from being on together: two of that kind, or one of it and one of
/// another kind. It is in the list of every kind for which `has_list` holds.
fn parts(was: u32, worn: &[u32], has_list: impl Fn(u32) -> bool) -> bool {
    let same = worn.iter().filter(|k| **k == was).count();
    same > 0 && worn.iter().any(|k| (*k != was || same > 1) && has_list(*k))
}

/// Where in the list of `kind` something is that keeps pieces of all these kinds from being on
/// together.
fn in_the_way(kind: u32, list: &[u32], kinds: &[u32]) -> Vec<usize> {
    // One piece is not in its own way.
    let is_worn = |other: u32| other != 0 && kinds.iter().filter(|k| **k == other).count() > usize::from(other == kind);
    (0..list.len()).filter(|at| is_worn(list[*at])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NECKLACE: u32 = 1;
    const TEE: u32 = 2;
    const TANK: u32 = 3;
    const HOODIE: u32 = 4;

    /// What the game does: of each piece of an outfit, by its kind, whether it stays. Something without
    /// a kind always does.
    fn kept(kinds: &[u32], list: impl Fn(u32) -> Vec<u32>) -> Vec<bool> {
        let mut off = BTreeSet::new();
        let mut out: Vec<bool> = kinds
            .iter()
            .rev()
            .map(|kind| {
                let stays = *kind == 0 || !off.contains(kind);
                if stays && *kind != 0 {
                    off.extend(list(*kind).into_iter().filter(|k| *k != 0));
                }
                stays
            })
            .collect();
        out.reverse();
        out
    }

    /// As in the game: a T-shirt and a hoodie don't push each other off, but both do so to a tank top.
    fn list(kind: u32) -> Vec<u32> {
        match kind {
            NECKLACE => Vec::from([NECKLACE]),
            TEE => Vec::from([TANK, TEE, 77]),
            TANK => Vec::from([HOODIE, TANK, TEE]),
            HOODIE => Vec::from([HOODIE, TANK]),
            _ => Vec::new(),
        }
    }

    #[test]
    fn the_later_piece_stays() {
        assert_eq!(kept(&[NECKLACE, TEE, NECKLACE], list), [false, true, true]);
        assert_eq!(kept(&[TEE, HOODIE], list), [true, true]);
        assert_eq!(kept(&[TANK, HOODIE], list), [false, true]);
        // What is left out pushes nothing off.
        assert_eq!(kept(&[TEE, TANK, HOODIE], list), [true, false, true]);
        assert_eq!(kept(&[0, 0, TEE], list), [true, true, true]);
    }

    #[test]
    fn only_what_is_worn_is_in_the_way() {
        assert_eq!(in_the_way(NECKLACE, &list(NECKLACE), &[NECKLACE, TEE]), [0usize; 0]);
        assert_eq!(in_the_way(NECKLACE, &list(NECKLACE), &[NECKLACE, TEE, NECKLACE]), [0]);
        assert_eq!(in_the_way(TEE, &list(TEE), &[TANK, TEE]), [0]);
        assert_eq!(in_the_way(TANK, &list(TANK), &[TEE, TANK, HOODIE]), [0, 2]);
        assert_eq!(in_the_way(TEE, &[0, 0], &[0, 0, TEE]), [0usize; 0]);
    }

    #[test]
    fn only_what_parts_what_is_worn_stays_out() {
        let is = |kind: u32| move |k: u32| k == kind;
        // The T-shirt's entry for the tank top, and the other way round.
        assert!(parts(TANK, &[TANK, TEE, NECKLACE], is(TEE)) && parts(TEE, &[TANK, TEE], is(TANK)));
        assert!(!parts(TANK, &[TEE, NECKLACE], is(TEE)), "the tank top is off");
        assert!(!parts(TANK, &[TANK, NECKLACE], is(TEE)), "the T-shirt is");
        assert!(parts(NECKLACE, &[NECKLACE, NECKLACE, TEE], is(NECKLACE)), "two of one kind");
        assert!(!parts(NECKLACE, &[NECKLACE, TEE], is(NECKLACE)), "one is not in its own way");
        // Kinds can share a list: then it is about another one that has it, too.
        assert!(parts(TEE, &[TEE, HOODIE], |k| k == TEE || k == HOODIE));
    }

    /// What the mod took out so that all of `worn` goes on, and what of that stays out.
    fn left_out(worn: &[u32]) -> impl Fn(u32) -> Vec<u32> + '_ {
        move |kind: u32| {
            let mut out = list(kind);
            for at in in_the_way(kind, &out.clone(), worn) {
                if parts(out[at], worn, |k| k == kind) {
                    out[at] = 0;
                }
            }
            out
        }
    }

    /// A hat from the wheel, or the strap of a gun on the shoulder: the game puts the clothes together anew, with
    /// that last.
    #[test]
    fn all_of_it_stays_on_with_something_from_the_game() {
        const HAT: u32 = 5;
        const STRAP: u32 = 6;
        let worn = [TANK, TEE, NECKLACE, NECKLACE, NECKLACE];
        for new in [HAT, STRAP] {
            let with_new = [&worn[..], &[new]].concat();
            assert_eq!(kept(&with_new, list), [false, true, false, false, true, true], "the game's own way");
            assert_eq!(kept(&with_new, left_out(&worn)), [true; 6]);
        }
        // A T-shirt from a store takes the place of the one that is on, and leaves the tank top alone.
        assert_eq!(kept(&[TANK, TEE, TEE], left_out(&worn)), [true, false, true]);
        // With a single one of each kind, the game's rules are all back.
        assert_eq!(kept(&[NECKLACE, NECKLACE], left_out(&[TEE, NECKLACE])), [false, true]);
    }

    #[test]
    fn without_what_is_in_the_way_all_of_it_stays() {
        for kinds in [&[NECKLACE; 3][..], &[TANK, TEE, HOODIE, TEE], &[HOODIE, TANK, NECKLACE, NECKLACE]] {
            let lifted = |kind: u32| {
                let mut out = list(kind);
                for at in in_the_way(kind, &out.clone(), kinds) {
                    out[at] = 0;
                }
                out
            };
            assert!(kept(kinds, lifted).iter().all(|k| *k), "{kinds:?}");
        }
    }
}
