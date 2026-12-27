//! How much a character can wear at once.
//!
//! Many clothes bring bones of their own, which the game adds to the character's skeleton. It stops
//! when there are more than [`MOST`], and that number must stay: the table it fills has no more room.
//! So the bones of an outfit are counted once it is loaded and before anybody wears it ([`count`]).
//!
//! Something else can still bring too many, like gear that the game itself adds. For that there is a
//! net under the two places where the game puts skeletons together ([`install`]): it leaves out what
//! is too much. Exact copies of a part go first. The game looks a bone up by its number and takes the
//! first one it finds, so nothing ever moves with a copy.
//!
//! The game also has room for only so many shapes ([`MOST_SHAPES`]), and doesn't look whether they fit.
//!
//! The limit, the reason for it and what may be left out are from KucaMeow's Appearance Menu
//! (GPL-3.0-or-later, https://github.com/viper-mods/mod-appearance-menu).

use alloc::vec::Vec;

use viper::outfit_drawables::Mem;
use viper_rt::layout::game::ped_outfit as po;

/// The most bones the game can handle.
pub const MOST: u32 = 1140;
/// The most parts a skeleton can have.
const MOST_PARTS: usize = 48;
/// The most shapes. The list the game makes of those with bones has room for 64, and what the
/// character holds comes on top.
const MOST_SHAPES: u32 = 58;
/// The most without the room that [`crate::palettes`] makes.
const MOST_SHAPES_BY_ITSELF: u32 = 24;

/// What an outfit brings together with the character's own body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub bones: u32,
    /// The same without exact copies.
    pub unique: u32,
    pub parts: u32,
    /// There are more parts than fit.
    pub is_full: bool,
    pub shapes: u32,
}

impl Count {
    /// Whether the game can handle it; with the net, copies don't count. `has_room`: the mod makes the
    /// room for what many shapes move with.
    pub fn fits(self, has_net: bool, has_room: bool) -> bool {
        let shapes = if has_room { MOST_SHAPES } else { MOST_SHAPES_BY_ITSELF };
        !self.is_full && self.shapes <= shapes && if has_net { self.unique } else { self.bones } <= MOST
    }
}

/// Which of `n` parts to leave out so that there are `most` bones at most: one bit for each. Copies go
/// first, then what came last. The first part is the body and stays.
fn leave_out(n: usize, most: u32, bones: impl Fn(usize) -> u32, is_new: impl Fn(usize) -> bool, is_copy: impl Fn(usize) -> bool) -> u64 {
    let mut total: u32 = (0..n).map(&bones).sum();
    let mut out = 0u64;
    for (only_copies, new) in [(true, true), (true, false), (false, true), (false, false)] {
        for i in (1..n).rev().filter(|i| is_new(*i) == new) {
            if total <= most {
                return out;
            }
            if out & 1 << i == 0 && bones(i) > 0 && (!only_copies || is_copy(i)) {
                total -= bones(i);
                out |= 1 << i;
            }
        }
    }
    out
}

/// An outfit the game has loaded: its pieces, 24 bytes each with the hash first, and the list of what
/// they need for being drawn from far away, 8 bytes each. Lists are `u32 room, u32 count, pointer`.
mod loaded {
    pub const ITEM_COUNT: usize = 0x18C;
    pub const ITEMS: usize = 0x190;
    pub const ITEM_SIZE: usize = 24;
    pub const ITEMS_MOST: u32 = 256;
    pub const FAR_COUNT: usize = 0x234;
    pub const FAR: usize = 0x238;
    pub const FAR_MOST: u32 = 2048;
}

/// The slots of the shapes that the pieces of a loaded outfit have from far away, which is what the
/// game goes by. Some have a second one that the game may take instead, with strings or a hood that
/// move; those count too. `None` unless `items` are in it: then it isn't what it is taken for.
fn far_shapes<M: Mem>(m: &M, outfit: usize, items: &[u32]) -> Option<Vec<u32>> {
    let n = m.u32(outfit + loaded::ITEM_COUNT).filter(|n| (1..=loaded::ITEMS_MOST).contains(n))?;
    let at = m.ptr(outfit + loaded::ITEMS)?;
    let has: Option<Vec<u32>> = (0..n as usize).map(|i| m.u32(at + loaded::ITEM_SIZE * i)).collect();
    let has = has?;
    if items.is_empty() || !items.iter().all(|i| has.contains(i)) {
        return None;
    }
    let n = m.u32(outfit + loaded::FAR_COUNT).filter(|n| (1..=loaded::FAR_MOST).contains(n))?;
    let at = m.ptr(outfit + loaded::FAR)?;
    let mut shapes = Vec::new();
    for i in 0..n as usize {
        let e = at + po::DEP_SIZE * i;
        let (slot, kind, detail) = (m.u32(e + po::DEP_OBJECT)?, m.u16(e + po::DEP_KIND)?, m.u8(e + po::DEP_DETAIL)?);
        if detail != po::DETAIL_LOW {
            return None;
        }
        // Others are textures and the like.
        if matches!(kind, po::DEP_KIND_DRAWABLE | po::DEP_KIND_DRAWABLE_ALT) && slot & po::SLOT_MASK != po::SLOT_MASK {
            shapes.push(slot);
        }
    }
    Some(shapes)
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub use live::{count, install, is_installed, remove, report, was_short};

#[cfg(not(all(windows, target_arch = "x86_64")))]
mod elsewhere {
    pub fn count(_: viper::appearance::Outfit, _: &[u32]) -> Option<super::Count> {
        None
    }
    pub fn install() {}
    pub fn is_installed() -> bool {
        false
    }
    pub fn remove() {}
    pub fn was_short() -> bool {
        false
    }
    pub fn report() {}
}
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub use elsewhere::{count, install, is_installed, remove, report, was_short};

#[cfg(all(windows, target_arch = "x86_64"))]
mod live {
    use core::mem::transmute;
    use core::ptr;
    use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

    use alloc::vec::Vec;

    use viper::appearance::Outfit;
    use viper::outfit_drawables as drawables;
    use viper_rt::layout::game as cmd;
    use viper_rt::link::game_addr;

    use super::{far_shapes, leave_out, Count, MOST, MOST_PARTS};
    use crate::catalog::{code_is, Reader};
    use crate::fast;
    use crate::place::Place;

    /// `bool (u32 n, drawable**, u32* ids or 0, Parts*, Names* or 0)`: adds the skeleton parts of
    /// drawables to a list, each once. `false` if there are too many.
    const COLLECT: (u32, [u8; 16]) =
        (0x047A_F200, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x68]);
    /// `(component, bool out[3], u32 n, part**, Names* or 0)`: gives a skeleton these parts.
    const SET_PARTS: (u32, [u8; 16]) =
        (0x047A_F420, [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x40, 0xC5, 0xF9, 0x7F, 0x7C, 0x24, 0x30]);
    /// `container* (request id*)`: what an outfit has loaded.
    const CONTAINER: (u32, [u8; 16]) =
        (0x0277_8940, [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8D, 0x74, 0x24, 0x28, 0x48, 0x89, 0xCA, 0x48]);

    type Collect = extern "C" fn(u32, *const usize, *const u32, *mut Parts, *mut Names) -> bool;
    type SetParts = extern "C" fn(usize, *mut [u8; 3], u32, *const usize, *mut Names) -> usize;
    type Merge = extern "C" fn(usize, *mut [u8; 3], u32, *const usize, *const u32) -> usize;
    type Container = extern "C" fn(*const [u64; 2]) -> usize;

    /// The two places where the game puts skeletons together: for people, and for everything else.
    static PEOPLE: Place =
        Place::new(0x035B_6731, [0xC3, 0x48, 0xC7, 0x44, 0x24, 0x20, 0, 0, 0, 0, 0xE8], || merge::<0> as *const () as usize, None);
    static OTHERS: Place = Place::new(
        0x037E_4EDF,
        [0x89, 0xF2, 0x48, 0x89, 0x4C, 0x24, 0x20, 0x4C, 0x89, 0xE1, 0xE8],
        || merge::<1> as *const () as usize,
        None,
    );

    static INSTALLED: AtomicBool = AtomicBool::new(false);
    /// How often the net had to leave something out; the bones before and after the last time, the
    /// parts that were copies, and all that were left out.
    static CUTS: AtomicU32 = AtomicU32::new(0);
    static LAST: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
    static TOLD: AtomicU32 = AtomicU32::new(0);
    /// The last skeleton that had to go without more than copies.
    static SHORT: AtomicUsize = AtomicUsize::new(0);

    /// A list of skeleton parts as the game makes it.
    #[repr(C)]
    struct Parts {
        list: [usize; MOST_PARTS],
        count: u32,
    }

    /// What goes with it if the drawables have ids.
    #[repr(C)]
    struct Names {
        list: [u32; MOST_PARTS],
        count: u32,
    }

    // A component's skeleton, and the parts in it.
    const COMPONENT_HOLDER: usize = 0x80;
    const HOLDER_SKELETON: usize = 0x40;
    const SKELETON_COUNT: usize = 0x14;
    const SKELETON_PARTS: usize = 0x18;
    // A part, and its bones.
    const PART_BONES: usize = 0x28;
    const PART_COUNT: usize = 0x6C;
    const BONE_SIZE: usize = 0x50;
    const BONE_NUMBER: usize = 0x1C;

    /// # Safety
    /// There is a `T` at `at`.
    unsafe fn read<T: Copy>(at: usize) -> T {
        (at as *const T).read_unaligned()
    }

    /// # Safety
    /// `part` is a skeleton part that the game has loaded, or 0. So are the others below.
    unsafe fn bones(part: usize) -> u32 {
        if part == 0 {
            return 0;
        }
        read::<u16>(part + PART_COUNT) as u32
    }

    /// Whether two parts have the same bones in the same order.
    unsafe fn is_same(a: usize, b: usize) -> bool {
        let n = bones(a);
        if n == 0 || n != bones(b) {
            return false;
        }
        let (a, b) = (read::<usize>(a + PART_BONES), read::<usize>(b + PART_BONES));
        let number = |list: usize, i: usize| read::<u32>(list + i * BONE_SIZE + BONE_NUMBER);
        a != 0 && b != 0 && (0..n as usize).all(|i| number(a, i) == number(b, i))
    }

    unsafe fn is_copy(parts: &[usize], i: usize) -> bool {
        parts[..i].iter().any(|k| is_same(parts[i], *k))
    }

    unsafe fn collect(body: usize, n: u32, drawables: *const usize, ids: *const u32) -> (Parts, Names, bool) {
        // It would look at the first part even if there is none.
        let first = (body != 0) as u32;
        let mut parts = Parts { list: [0; MOST_PARTS], count: first };
        let mut names = Names { list: [0; MOST_PARTS], count: first };
        parts.list[0] = body;
        let f: Collect = transmute(game_addr(COLLECT.0));
        let names_at = if ids.is_null() { ptr::null_mut() } else { &raw mut names };
        let has_all = f(n, drawables, ids, &raw mut parts, names_at);
        (parts, names, has_all)
    }

    /// Instead of the game's function that gives a skeleton all the parts it needs. Several threads
    /// can be in here at once, for different skeletons.
    extern "C" fn merge<const PLACE: usize>(comp: usize, out: *mut [u8; 3], n: u32, drawables: *const usize, ids: *const u32) -> usize {
        // SAFETY: these are what the game calls its own function with, which reads the same things.
        unsafe {
            if !thin(comp, out, n, drawables, ids) {
                let went = if PLACE == 0 { &PEOPLE } else { &OTHERS }.went.load(Acquire);
                transmute::<usize, Merge>(went)(comp, out, n, drawables, ids);
            }
        }
        0
    }

    /// Does what the game's function does, but without what is too much. `false`: nothing is, so the
    /// game can do it.
    unsafe fn thin(comp: usize, out: *mut [u8; 3], n: u32, drawables: *const usize, ids: *const u32) -> bool {
        let holder: usize = read(comp + COMPONENT_HOLDER);
        let skeleton: usize = if holder == 0 { 0 } else { read(holder + HOLDER_SKELETON) };
        if skeleton == 0 || n == 0 {
            return false;
        }
        let (mut parts, mut names, has_all) = collect(read(skeleton + SKELETON_PARTS), n, drawables, ids);
        let count = (parts.count as usize).min(MOST_PARTS);
        let list = &parts.list[..count];
        let before: u32 = list.iter().map(|p| bones(*p)).sum();
        if before <= MOST {
            return false;
        }
        // What is in the skeleton already is older than the rest.
        let old: [usize; MOST_PARTS] = read(skeleton + SKELETON_PARTS);
        let old = &old[..(read::<u32>(skeleton + SKELETON_COUNT) as usize).min(MOST_PARTS)];
        let gone = leave_out(count, MOST, |i| bones(list[i]), |i| !old.contains(&list[i]), |i| is_copy(list, i));
        let copies = (0..count).filter(|i| gone & 1 << i != 0 && is_copy(list, *i)).count();
        let mut kept = 0;
        for i in (0..count).filter(|i| gone & 1 << i == 0) {
            parts.list[kept] = parts.list[i];
            names.list[kept] = names.list[i];
            kept += 1;
        }
        names.count = kept as u32;
        let after: u32 = parts.list[..kept].iter().map(|p| bones(*p)).sum();
        for (at, value) in LAST.iter().zip([before, after, copies as u32, gone.count_ones()]) {
            at.store(value, Relaxed);
        }
        CUTS.fetch_add(1, Release);
        if gone.count_ones() as usize > copies {
            SHORT.store(skeleton, Release);
        }
        let f: SetParts = transmute(game_addr(SET_PARTS.0));
        f(comp, out, kept as u32, parts.list.as_ptr(), if ids.is_null() { ptr::null_mut() } else { &raw mut names });
        (*out)[2] = !has_all as u8;
        true
    }

    fn is_known() -> bool {
        code_is(COLLECT.0, &COLLECT.1)
    }

    /// Puts the net in place, once. Where another mod has one of its own, it isn't needed.
    pub fn install() {
        if INSTALLED.load(Acquire) {
            return;
        }
        if !is_known() || !code_is(SET_PARTS.0, &SET_PARTS.1) {
            return;
        }
        for place in [&PEOPLE, &OTHERS] {
            // SAFETY: a change of clothes only starts in a running game.
            if let Err(why) = unsafe { place.take() } {
                viper::log!("no net under the number of bones: {why}");
                return remove();
            }
        }
        INSTALLED.store(true, Release);
        viper::log!("a net keeps skeletons at {MOST} bones");
    }

    pub fn is_installed() -> bool {
        INSTALLED.load(Acquire)
    }

    pub fn remove() {
        INSTALLED.store(false, Release);
        for place in [&PEOPLE, &OTHERS] {
            // SAFETY: as above.
            if let Err(why) = unsafe { place.give_back() } {
                viper::log!("bones: can't put the game's code back at {:#x}: {why}", place.at);
            }
        }
    }

    /// Whether the player's character had to go without more than copies since the last time.
    pub fn was_short() -> bool {
        let skeleton = SHORT.swap(0, AcqRel);
        skeleton != 0 && fast::skeleton() == Some(skeleton)
    }

    /// Writes to the log what the net did since the last time.
    pub fn report() {
        let cuts = CUTS.load(Acquire);
        let new = cuts.wrapping_sub(TOLD.swap(cuts, Relaxed));
        if new > 0 {
            let [before, after, copies, all] = [0, 1, 2, 3].map(|i| LAST[i].load(Relaxed));
            viper::log!("too many bones for the game, {new} times: {before}, now {after}; left out {all} parts, {copies} of them copies");
        }
    }

    /// The bones the player's character has in a loaded outfit with these pieces. `None` if that can't
    /// be told.
    pub fn count(outfit: Outfit, items: &[u32]) -> Option<Count> {
        if !is_known() || !code_is(CONTAINER.0, &CONTAINER.1) {
            return None;
        }
        let skeleton = fast::skeleton()?;
        // SAFETY: the bytes of both functions were checked; the outfit is loaded and ours, so what it
        // refers to stays.
        unsafe {
            let find: Container = transmute(game_addr(CONTAINER.0));
            let id = fast::request_id(outfit);
            let container = find(&raw const id);
            if container == 0 {
                return None;
            }
            let m = Reader::default();
            let store = game_addr(cmd::DWD_STORE);
            let far = far_shapes(&m, container, items)?;
            let shapes: Vec<usize> = far.iter().map(|s| drawables::resolve_slot(&m, store, *s).drawable).filter(|d| *d != 0).collect();
            if shapes.is_empty() {
                return None;
            }
            let (parts, _, has_all) = collect(read(skeleton + SKELETON_PARTS), shapes.len() as u32, shapes.as_ptr(), ptr::null());
            let list = &parts.list[..(parts.count as usize).min(MOST_PARTS)];
            Some(Count {
                bones: list.iter().map(|p| bones(*p)).sum(),
                unique: (0..list.len()).filter(|i| !is_copy(list, *i)).map(|i| bones(list[i])).sum(),
                parts: list.len() as u32,
                is_full: !has_all,
                shapes: far.len() as u32,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parts as `(bones, new, copy)`.
    fn out(parts: &[(u32, bool, bool)], most: u32) -> u64 {
        leave_out(parts.len(), most, |i| parts[i].0, |i| parts[i].1, |i| parts[i].2)
    }

    /// Memory with some words in it.
    struct Fake(alloc::collections::BTreeMap<usize, u8>);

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

    /// An outfit with pieces 0xA and 0xB, and these things they need: `(slot, kind, detail)`.
    fn outfit(needs: &[(u32, u16, u8)]) -> Fake {
        let (at, items, far) = (0x10_0000, 0x20_0000usize, 0x30_0000usize);
        let mut m = Fake(Default::default());
        m.put(at + 0x18C, &2u32.to_le_bytes());
        m.put(at + 0x190, &items.to_le_bytes());
        m.put(items, &0xAu32.to_le_bytes());
        m.put(items + 24, &0xBu32.to_le_bytes());
        m.put(at + 0x230, &216u32.to_le_bytes());
        m.put(at + 0x234, &(needs.len() as u32).to_le_bytes());
        m.put(at + 0x238, &far.to_le_bytes());
        for (i, (slot, kind, detail)) in needs.iter().enumerate() {
            m.put(far + 8 * i, &slot.to_le_bytes());
            m.put(far + 8 * i + 4, &kind.to_le_bytes());
            m.put(far + 8 * i + 6, &[*detail, 0]);
        }
        m
    }

    #[test]
    fn an_outfit_tells_what_it_has_from_far_away() {
        // As read from the game: a shape, another, a second one for that, and a texture.
        let m = outfit(&[(0x0080_75D1, 0, 2), (0x0080_A7C9, 0, 2), (0x0080_9928, 1, 2), (0x0A00_91A2, 0x70A, 2), (0x3F_FFFF, 0, 2)]);
        assert_eq!(far_shapes(&m, 0x10_0000, &[0xB, 0xA]), Some(Vec::from([0x0080_75D1, 0x0080_A7C9, 0x0080_9928])));
        // Something else, or the list for another distance.
        assert_eq!(far_shapes(&m, 0x10_0000, &[0xA, 0xC]), None);
        assert_eq!(far_shapes(&m, 0x10_0000, &[]), None);
        assert_eq!(far_shapes(&m, 0x18_0000, &[0xA]), None);
        assert_eq!(far_shapes(&outfit(&[(0x0080_75D1, 0, 0)]), 0x10_0000, &[0xA]), None);
        assert_eq!(far_shapes(&outfit(&[]), 0x10_0000, &[0xA]), None);
    }

    #[test]
    fn nothing_goes_while_there_is_room() {
        assert_eq!(out(&[(800, false, false), (232, true, true)], 1140), 0);
        assert_eq!(out(&[(800, false, false), (340, true, false)], 1140), 0);
        assert_eq!(out(&[], 1140), 0);
    }

    #[test]
    fn copies_go_first_and_only_as_many_as_needed() {
        let parts = [(868, false, false), (232, false, false), (232, true, true), (30, true, false), (232, true, true)];
        // 1594 bones: without one copy it is 1362, without both 1130.
        assert_eq!(out(&parts, 1140), 1 << 4 | 1 << 2);
        assert_eq!(out(&parts, 1400), 1 << 4);
    }

    #[test]
    fn then_the_newest_and_never_the_body() {
        let parts = [(868, false, false), (100, false, false), (90, true, false), (100, true, false)];
        assert_eq!(out(&parts, 1140), 1 << 3);
        // What was there before stays longest.
        let parts = [(868, false, false), (100, true, false), (90, false, false), (100, true, false)];
        assert_eq!(out(&parts, 960), 1 << 3 | 1 << 1);
        assert_eq!(out(&parts, 10), 0b1110);
    }

    #[test]
    fn a_part_without_bones_is_left_alone() {
        assert_eq!(out(&[(1000, false, false), (200, true, false), (0, true, false)], 1140), 1 << 1);
    }

    #[test]
    fn copies_only_count_without_the_net() {
        let c = Count { bones: 1300, unique: 1100, parts: 20, is_full: false, shapes: 20 };
        assert!(c.fits(true, true) && !c.fits(false, true));
        assert!(!Count { is_full: true, ..c }.fits(true, true));
        assert!(Count { bones: MOST, unique: MOST, ..c }.fits(false, true));
        assert!(!Count { bones: MOST + 1, unique: MOST + 1, ..c }.fits(true, true));
    }

    #[test]
    fn many_shapes_need_more_room() {
        let c = Count { bones: 900, unique: 900, parts: 20, is_full: false, shapes: 26 };
        assert!(c.fits(true, true) && !c.fits(true, false));
        assert!(Count { shapes: 20, ..c }.fits(true, false));
        assert!(!Count { shapes: 64, ..c }.fits(true, true));
    }
}
