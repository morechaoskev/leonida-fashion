//! Dressing in separate steps, so that clothes can be streamed in before they are needed.
//!
//! VIper's own `Outfit::apply` streams and dresses in one go, and answers only once the ped wears
//! exactly the outfit, which some pieces never do.
//!
//! From KucaMeow's Appearance Menu (GPL-3.0-or-later,
//! https://github.com/viper-mods/mod-appearance-menu).

use alloc::vec::Vec;

use viper::appearance::{Item, Outfit};
use viper::outfit_drawables::{resolve_slot, Mem};
use viper::{Error, Game, Ped, Result, ScriptHandle};
use viper_rt::command::{self as raw, Args};
use viper_rt::engine;
use viper_rt::hash::joaat;
use viper_rt::layout::game::{self as cmd, native_mesh as nm};
use viper_rt::link::game_addr;

use crate::catalog;

/// An outfit the game is streaming in, or has.
#[derive(Clone)]
pub struct Ready {
    /// What the game took of what was asked for.
    pub items: Vec<Item>,
    pub outfit: Outfit,
}

/// `bool (u32 table, u32 piece, u32 style)`: whether a piece has a style.
const HAS_STYLE: (u32, [u8; 16]) =
    (0x03E4_7940, [0x56, 0x53, 0x48, 0x83, 0xec, 0x28, 0x44, 0x89, 0xc6, 0x89, 0xcb, 0xe8, 0x60, 0xe6, 0x21, 0xfc]);
/// `Tag* (u32 piece, u32 style, u32 table)`: what a style needs to be allowed, if anything.
const NEEDS: (u32, [u8; 16]) =
    (0x03E4_9960, [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x89, 0xd6, 0x89, 0xca, 0x44, 0x89, 0xc3, 0x44, 0x89]);
const NEEDED_ID: usize = 8;
/// `(u64 id)`: puts an id on the game's list of what is allowed, once. Adding a piece checks the
/// list, and so does loading an outfit.
const ALLOW: (u32, [u8; 16]) =
    (0x0277_6A40, [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x05, 0x8e, 0x2a]);
/// The outfits' lock (recursive), and how to take it and let go of it.
const ENTER: (u32, [u8; 16]) =
    (0x0000_4B40, [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x69, 0x1c, 0x48]);
const LEAVE: (u32, [u8; 16]) =
    (0x04D9_DAB0, [0x48, 0x8b, 0x01, 0xff, 0x49, 0x10, 0x75, 0x2a, 0x49, 0xb8, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff]);

fn supported() -> bool {
    [HAS_STYLE, NEEDS, ALLOW, ENTER, LEAVE].iter().all(|(rva, want)| catalog::is_callable(*rva, want))
}

fn has_style(i: Item) -> bool {
    // SAFETY: the function's first bytes were checked; it only looks in the piece table.
    let f: extern "C" fn(u32, u32, u32) -> bool = unsafe { core::mem::transmute(game_addr(HAS_STYLE.0)) };
    f(0, i.hash, i.variant)
}

/// Allows a style the game keeps out unless the story needs it.
fn allow(i: Item) {
    // SAFETY: the first bytes of all four functions were checked; this runs in the hook, under the
    // lock the game itself holds when it changes the list.
    unsafe {
        let needs: extern "C" fn(u32, u32, u32) -> usize = core::mem::transmute(game_addr(NEEDS.0));
        let allow: extern "C" fn(u64) = core::mem::transmute(game_addr(ALLOW.0));
        let enter: extern "C" fn(usize) = core::mem::transmute(game_addr(ENTER.0));
        let leave: extern "C" fn(usize) = core::mem::transmute(game_addr(LEAVE.0));
        let lock = game_addr(cmd::OUTFIT_LOCK);
        enter(lock);
        let tag = needs(i.hash, i.variant, 0);
        let id = if tag == 0 { 0 } else { (tag as *const u8).add(NEEDED_ID).cast::<u64>().read_unaligned() };
        if id != 0 {
            allow(id);
        }
        leave(lock);
    }
}

/// Allows all the styles of these pieces.
pub fn allow_all(want: &[Item]) {
    if supported() {
        for &i in want.iter().filter(|&&i| has_style(i)) {
            allow(i);
        }
    }
}

/// Starts streaming an outfit.
pub fn prepare(g: &Game<'_>, want: &[Item]) -> Result<Ready> {
    allow_all(want);
    let outfit = Outfit::new(g)?;
    let items: Vec<Item> = want.iter().copied().filter(|&i| outfit.add(g, i).is_ok()).collect();
    for i in want.iter().filter(|i| !items.contains(i)) {
        viper::log!("refused piece {:08X} style {:08X}", i.hash, i.variant);
    }
    // SAFETY: inside VIper's hook, where actions and timers run; a handle of our own.
    if items.is_empty() || !unsafe { engine::outfit_request(outfit.handle()) } {
        outfit.release(g);
        return Err(Error::Refused("the game won't load these clothes"));
    }
    Ok(Ready { items, outfit })
}

/// `(u32 id) -> the look of a ped`, by the id the ped has for it.
const LOOK_OF: (u32, [u8; 12]) = (0x00FE_83B0, [0x89, 0xc8, 0x25, 0x00, 0x00, 0x3e, 0x00, 0x3d, 0x00, 0x00, 0x06, 0x00]);
const PED_LOOK: usize = 0x9C;

/// Whether all that somebody has on can be told, also two pieces of one kind.
pub fn sees_all() -> bool {
    catalog::code_is(LOOK_OF.0, &LOOK_OF.1)
}

/// Where a ped's look is.
fn look_of(ped: &Ped<'_>) -> Option<usize> {
    let id = catalog::number(ped.entity().address() + PED_LOOK).filter(|id| *id != 0 && sees_all())? as u32;
    // SAFETY: the function's first bytes were checked; it only looks the id up.
    let f: extern "C" fn(u32) -> usize = unsafe { core::mem::transmute(game_addr(LOOK_OF.0)) };
    Some(f(id)).filter(|at| *at != 0)
}

/// Every piece a ped has on, each with its style if that can be told.
fn look(ped: &Ped<'_>) -> Option<Vec<(u32, Option<u32>)>> {
    catalog::all_on(look_of(ped)?)
}

/// The pieces a ped has on for which `is` holds.
pub fn having(ped: &Ped<'_>, is: impl Fn(u32) -> bool) -> Vec<u32> {
    look(ped).unwrap_or_default().into_iter().map(|p| p.0).filter(|h| is(*h)).collect()
}

/// The outfits the game makes a ped's look of right now, by their sort. It takes no other one once there are
/// [`catalog::QUEUE_MOST`]. `None` if that can't be told.
pub fn queue(ped: &Ped<'_>) -> Option<Vec<Option<u8>>> {
    catalog::queue(look_of(ped)?)
}

/// `Entity (Ped)`: the first thing somebody carries. VISE's list of the game's commands
/// (https://github.com/letilav0/VISE) has this as its likely name.
const CARRIES: u64 = 0xB0D3_D669_27F9_32D5;

/// Whether somebody has something in their hands, like a bag of loot.
pub fn carries(g: &Game<'_>, ped: ScriptHandle) -> bool {
    let mut a = Args::new();
    a.handle(ped);
    // SAFETY: (Handle ped) -> Handle, as its code reads them.
    let what = unsafe { g.call_by_hash(CARRIES, &a, 2) }.map(|r| r.handle());
    what.is_some_and(|h| g.entity_from_handle(h).is_ok())
}

/// Everything a ped has on, and the pieces the game draws on it, for [`crate::dress::watch`].
#[cfg(feature = "watch")]
pub fn seen(ped: &Ped<'_>) -> (Vec<u32>, Vec<u32>) {
    let mut lists = (look(ped).unwrap_or_default().into_iter().map(|p| p.0).collect::<Vec<u32>>(), drawn(ped));
    lists.0.sort_unstable();
    lists.1.sort_unstable();
    lists
}

/// Every piece a ped has on with its style, if that can be told.
pub fn styles_on(ped: &Ped<'_>) -> Vec<(u32, u32)> {
    look(ped).unwrap_or_default().into_iter().filter_map(|(hash, style)| Some((hash, style?))).collect()
}

/// What the ped wears; nothing if that can't be told right now. The game itself only names one piece
/// of each kind. Another one counts if it is one of `known`, the ones it is most likely to be first.
pub fn on<'a>(g: &Game<'_>, ped: &Ped<'_>, known: impl Iterator<Item = &'a Item> + Clone) -> Result<Vec<Item>> {
    let now = Outfit::of(g, ped)?;
    let mut items = now.items(g);
    now.release(g);
    for (hash, style) in look(ped).unwrap_or_default() {
        if !items.iter().any(|i| i.hash == hash) {
            // In whatever style it is on.
            let as_on = |i: &Item| Item { hash, variant: style.unwrap_or(i.variant) };
            items.extend(known.clone().find(|i| i.hash == hash).map(as_on));
        }
    }
    Ok(items)
}

/// Writes to the log what is worn differently from what was asked for.
pub fn log_difference(worn: &[Item], want: &[Item]) {
    for i in want.iter().filter(|i| !worn.contains(i)) {
        viper::log!("not worn yet: {:08X} style {:08X}", i.hash, i.variant);
    }
    for i in worn.iter().filter(|i| !want.contains(i)) {
        viper::log!("still worn: {:08X} style {:08X}", i.hash, i.variant);
    }
}

/// What the game knows the loaded outfit by.
pub fn request_id(o: Outfit) -> [u64; 2] {
    let mut a = Args::new();
    a.u32(o.handle());
    // SAFETY: (u32 outfit) -> 12-byte request id in two slots.
    let r = unsafe { raw::call(&cmd::OUTFIT_REQUEST_ID, &a, 2) };
    [r.0[0], r.0[1] & 0xFFFF_FFFF]
}

pub fn is_loaded(o: Outfit) -> bool {
    let id = request_id(o);
    let mut a = Args::new();
    a.u64(id[0]).u64(id[1]);
    // SAFETY: (12-byte request id in two slots) -> bool.
    unsafe { raw::call(&cmd::OUTFIT_REQUEST_IS_LOADED, &a, 1) }.bool()
}

/// Dresses the ped in a loaded outfit; it changes over the next frames.
pub fn apply(o: Outfit, ped: ScriptHandle) -> bool {
    let id = request_id(o);
    let mut a = Args::new();
    a.handle(ped).u64(id[0]).u64(id[1]).bool(false);
    // SAFETY: (Handle ped, 12-byte request id in two slots, bool) -> bool.
    unsafe { raw::call(&cmd::PED_APPLY_OUTFIT_REQUEST, &a, 1) }.bool()
}

/// `(ped) -> its skeleton`.
const SKELETON: (u32, [u8; 12]) = (0x04E2_58A0, [0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce, 0xe8, 0x43, 0x00, 0x00]);
const BONES: usize = 0x1D4;

/// The skeleton of the player's character.
pub fn skeleton() -> Option<usize> {
    if !catalog::code_is(SKELETON.0, &SKELETON.1) {
        return None;
    }
    let ped = Some(engine::local_ped()).filter(|p| *p != 0)?;
    // SAFETY: the function's first bytes were checked; it takes a live ped, which the player's is.
    let skeleton = unsafe {
        let f: extern "C" fn(usize) -> usize = core::mem::transmute(game_addr(SKELETON.0));
        f(ped)
    };
    bones_of(skeleton).map(|_| skeleton)
}

fn bones_of(skeleton: usize) -> Option<i32> {
    catalog::number(skeleton + BONES).filter(|n| skeleton != 0 && (1..=4096).contains(n))
}

/// The bone the upper teeth hang on, and with them the grills. (Its name is from Modmee's Character Editor.)
const TEETH: u32 = joaat("fb_teeth_root_top");
/// Nobody has their mouth lower or higher than this above the middle of the body.
const MOUTH: core::ops::Range<f32> = 0.35..0.95;

/// How far above the middle of the body the player's character has their mouth, in metres.
pub fn mouth() -> Option<f32> {
    let skeleton = skeleton()?;
    // The game's own search, which VIper found for this version.
    let bone = viper::native_mesh::skeleton_bone_index(skeleton, TEETH)?;
    height_of(&catalog::Reader::default(), skeleton, usize::try_from(bone).ok()?).filter(|h| MOUTH.contains(h))
}

/// How far a bone is above the root of its skeleton. The bones of one follow each other: first each as seen
/// from the one it hangs on, then the root, then each as seen from the root's own place, then the number each
/// has in those lists.
fn height_of<M: Mem>(m: &M, skeleton: usize, bone: usize) -> Option<f32> {
    const UP: usize = 0x18;
    let (bones, n) = (m.ptr(skeleton + nm::SKEL_BUFFER)?, m.u32(skeleton + nm::SKEL_ACTIVE_BONES)? as usize);
    let all = m.u32(skeleton + nm::SKEL_TOTAL_BONES)? as usize;
    if n > 4096 || bone >= all {
        return None;
    }
    let up = |i: usize| m.u32(bones + nm::TRANSFORM_V_SIZE * i + UP).map(f32::from_bits);
    let i = m.u16(bones + nm::TRANSFORM_V_SIZE * (2 * n + 1) + bone * 2)? as usize;
    if i >= n {
        return None;
    }
    Some(up(n + 1 + i)? - up(n)?)
}

/// How many bones the player's character has with all they wear.
pub fn bones() -> Option<i32> {
    skeleton().and_then(bones_of)
}

/// What the game puts together to draw somebody, by VIper's names. VIper reads this too, but asks
/// Windows about every address first, which takes longer than a frame.
mod drawing {
    use viper_rt::layout::game::{native_mesh as nm, ped_outfit as po, ENTITY_DRAWABLE};

    pub const HANDLER: usize = ENTITY_DRAWABLE;
    /// The one that is being drawn, then the next one.
    pub const SETS: [usize; 2] = [nm::DH_RENDER_DATA_RENDER, nm::DH_RENDER_DATA_MAIN];
    pub const COUNT: usize = nm::RD_COMP_COUNT;
    pub const MOST: usize = 64;
    pub const PIECES: usize = nm::RD_COMP_RECORDS;
    pub const PIECE_SIZE: usize = po::RDREC_SIZE;
    pub const PIECE_HASH: usize = po::RDREC_ITEM_HASH;
    pub const SLOTS: [usize; 3] = [po::RDREC_OBJ_HD, po::RDREC_OBJ_MID, po::RDREC_OBJ_LOW];
    pub const SHAPES: usize = nm::RD_COMP_ENTRIES;
    pub const SHAPE_SIZE: usize = nm::COMP_ENTRY_STRIDE;
    pub const SHAPE: [usize; 3] = [nm::COMP_DRW_LOW, nm::COMP_DRW_MID, nm::COMP_DRW_HD];
}

/// The pieces the game draws on the ped now. A piece it wears but can't draw is not in here.
pub fn drawn(ped: &Ped<'_>) -> Vec<u32> {
    if !ped.entity().is_alive() {
        return Vec::new();
    }
    let m = catalog::Reader::default();
    pieces_drawn(&m, ped.entity().address(), game_addr(cmd::DWD_STORE)).unwrap_or_default()
}

/// The models of a piece somebody has on: near, further away and far, as far as they are loaded.
pub fn drawables_of<M: Mem>(m: &M, ped: usize, piece: u32, store: usize) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    let Some(handler) = m.ptr(ped + drawing::HANDLER) else { return found };
    for set in drawing::SETS.iter().filter_map(|o| m.ptr(handler + o)) {
        let n = m.u32(set + drawing::COUNT).map_or(0, |n| (n as usize).min(drawing::MOST));
        let (Some(pieces), Some(shapes)) = (m.ptr(set + drawing::PIECES), m.ptr(set + drawing::SHAPES)) else { continue };
        let is_it = |i: &usize| m.u32(pieces + drawing::PIECE_SIZE * i + drawing::PIECE_HASH) == Some(piece);
        for i in (0..n).filter(is_it) {
            let shown = drawing::SHAPE.iter().filter_map(|o| m.ptr(shapes + drawing::SHAPE_SIZE * i + o));
            let loaded = drawing::SLOTS.iter().filter_map(|o| m.u32(pieces + drawing::PIECE_SIZE * i + o)).map(|slot| resolve_slot(m, store, slot).drawable);
            for d in shown.chain(loaded).filter(|d| *d != 0) {
                if !found.contains(&d) {
                    found.push(d);
                }
            }
        }
    }
    found
}

fn pieces_drawn<M: Mem>(m: &M, ped: usize, store: usize) -> Option<Vec<u32>> {
    let handler = m.ptr(ped + drawing::HANDLER)?;
    let set = drawing::SETS.iter().find_map(|o| m.ptr(handler + o))?;
    let n = (m.u32(set + drawing::COUNT)? as usize).min(drawing::MOST);
    let (pieces, shapes) = (m.ptr(set + drawing::PIECES)?, m.ptr(set + drawing::SHAPES)?);
    let is_drawn = |i: &usize| {
        let (piece, shape) = (pieces + drawing::PIECE_SIZE * i, shapes + drawing::SHAPE_SIZE * i);
        drawing::SHAPE.iter().any(|o| m.ptr(shape + o).is_some())
            || drawing::SLOTS.iter().any(|o| m.u32(piece + o).is_some_and(|slot| resolve_slot(m, store, slot).drawable != 0))
    };
    let hash = |i| m.u32(pieces + drawing::PIECE_SIZE * i + drawing::PIECE_HASH).filter(|h| *h != 0);
    Some((0..n).filter(is_drawn).filter_map(hash).collect())
}

/// Whether two lists have the same pieces.
pub fn same(a: &[Item], b: &[Item]) -> bool {
    a.len() == b.len() && a.iter().all(|i| b.contains(i))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Memory of single bytes, by their address.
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

    #[test]
    fn a_bone_is_as_high_as_it_is_above_the_root() {
        const SKELETON: usize = 0x10_0000;
        const BONES: usize = 0x20_0000;
        const SIZE: usize = nm::TRANSFORM_V_SIZE;
        let mut m = Fake::default();
        m.put(SKELETON + nm::SKEL_BUFFER, &BONES.to_le_bytes());
        // Two of the three bones are in use: the last one comes first in the lists, the second is not there.
        m.put(SKELETON + nm::SKEL_ACTIVE_BONES, &2u32.to_le_bytes());
        m.put(SKELETON + nm::SKEL_TOTAL_BONES, &3u32.to_le_bytes());
        for (i, up) in [9.0f32, 9.0, 4.5, 5.125, 4.75].into_iter().enumerate() {
            m.put(BONES + SIZE * i + 0x18, &up.to_le_bytes());
        }
        for (i, place) in [1i16, -1, 0].into_iter().enumerate() {
            m.put(BONES + SIZE * 5 + i * 2, &place.to_le_bytes());
        }
        assert_eq!(height_of(&m, SKELETON, 2), Some(0.625));
        assert_eq!(height_of(&m, SKELETON, 0), Some(0.25));
        assert_eq!(height_of(&m, SKELETON, 1), None);
        assert_eq!(height_of(&m, SKELETON, 3), None);
        assert_eq!(height_of(&m, 0x30_0000, 0), None);
        assert_eq!(TEETH, viper::facial::joaat_lower("fb_teeth_root_top"));
    }
}
