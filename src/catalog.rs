//! Reads the game's own clothing list: every piece's hash, kind, styles and look, the ready-made
//! outfits, and the names behind the hashes.
//!
//! Two hash tables list the pieces and the outfits; a third maps name hashes to names. Before
//! anything is read, the instructions that load each table are compared with the expected bytes, and
//! every pointer is checked with the OS first.
//!
//! From KucaMeow's Appearance Menu (GPL-3.0-or-later,
//! https://github.com/viper-mods/mod-appearance-menu), reduced to what a wardrobe needs.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::cmp::Ordering;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};

use viper_rt::engine::rd;
use viper_rt::link::game_addr;
use viper_rt::sys::{self, Mutex};

use crate::words;

const NAMES: u32 = 0x099F_ED10;
const PIECES: u32 = 0x0AB5_66C0;
const OUTFITS: u32 = 0x0AB5_6730;
/// Instructions `mov reg, [rip+table]` that prove each address.
const SITES: [(u32, [u8; 7]); 5] = [
    (0x011D_6061, [0x0f, 0xb7, 0x15, 0x98, 0x07, 0x98, 0x09]),
    (0x011D_606D, [0x4c, 0x8b, 0x05, 0x84, 0x07, 0x98, 0x09]),
    (0x041A_8CA2, [0x48, 0x8b, 0x0d, 0x67, 0x60, 0x85, 0x05]),
    (0x03E4_6589, [0x48, 0x8b, 0x35, 0x30, 0x01, 0xd1, 0x06]),
    (0x03E4_65F9, [0x48, 0x8b, 0x35, 0x30, 0x01, 0xd1, 0x06]),
];

/// The kinds of pieces, sorted by hash (40 bytes each), and their count (`u16`). A kind's flag
/// byte says the game keeps it through every change of clothes: hair, skin, body parts.
const KINDS: u32 = 0x0AB5_67F8;
const KIND_SIZE: usize = 40;
const KIND_KEPT: usize = 0x20;
/// How many kinds it pushes off, and which.
const KIND_PUSHES: usize = 0x14;
const KIND_LIST: usize = 0x18;
const KIND_LIST_MOST: u32 = 2048;
const PIECE_KIND: usize = 0x18;

const PIECE_SIZE: usize = 0x58;
const OUTFIT_SIZE: usize = 0x50;
const PARENT: usize = 0x04;
const PRINT: usize = 0x44;
const VARIANT_COUNT: usize = 0x0C;
const VARIANTS: usize = 0x10;
const VARIANT_SIZE: usize = 0xB8;
const PROPS: usize = 0x30;
const PROP_COUNT: usize = 0x38;
/// The property that names a piece's default variant, and the game's usual variant.
const PROP_DEFAULT: u32 = 0x1C65_C1AA;
const USUAL_VARIANT: u32 = 0x44E2_1C90;
const OUTFIT_COUNT: usize = 0x3C;
const OUTFIT_ITEMS: usize = 0x40;

/// Memory the OS called readable. Asking takes up to a millisecond where the game keeps its things,
/// as Windows looks at every page from there on, so the answers are kept.
static KNOWN: Mutex<Vec<Span>> = Mutex::new(Vec::new());
const KNOWN_MOST: usize = 32;

/// From one address up to another.
type Span = (usize, usize);

/// Adds a span; the ones it touches become one with it.
fn learn(known: &mut Vec<Span>, mut new: Span) {
    known.retain(|s| {
        let is_apart = new.0 > s.1 || s.0 > new.1;
        if !is_apart {
            new = (new.0.min(s.0), new.1.max(s.1));
        }
        is_apart
    });
    if known.len() == KNOWN_MOST {
        known.remove(0);
    }
    known.push(new);
}

/// Checked reads; remembers the last memory region so most reads cost nothing.
#[derive(Default)]
pub struct Mem {
    lo: usize,
    hi: usize,
}

impl Mem {
    /// The readable memory around an address.
    fn span(p: usize) -> Option<Span> {
        // Kept only if a read is guarded too: the game may give memory back.
        let keep = sys::is_read_veh_installed();
        if keep {
            if let Some(s) = KNOWN.lock().iter().find(|s| (s.0..s.1).contains(&p)) {
                return Some(*s);
            }
        }
        let new = sys::query(p).filter(|r| r.readable()).map(|r| (r.base, r.base + r.size))?;
        if keep {
            learn(&mut KNOWN.lock(), new);
        }
        Some(new)
    }

    fn ok(&mut self, at: usize, len: usize) -> bool {
        if !(0x1_0000..0x7FFF_FFFE_0000).contains(&at) {
            return false;
        }
        let end = at + len;
        let mut p = at;
        while p < end {
            if !(self.lo..self.hi).contains(&p) {
                let Some(s) = Mem::span(p) else { return false };
                (self.lo, self.hi) = s;
            }
            if self.hi <= p {
                return false;
            }
            p = self.hi;
        }
        true
    }

    pub fn get<T: Copy>(&mut self, at: usize) -> Option<T> {
        let size = core::mem::size_of::<T>();
        if !self.ok(at, size) {
            return None;
        }
        if !sys::is_read_veh_installed() {
            // SAFETY: the range was just checked to be committed and readable.
            return Some(unsafe { rd(at) });
        }
        let mut out = MaybeUninit::<T>::zeroed();
        // SAFETY: a block of our own with room for `T`; every type read here is made of numbers, so
        // any bytes will do.
        let is_read = unsafe { sys::try_read_bytes(at, core::slice::from_raw_parts_mut(out.as_mut_ptr().cast::<u8>(), size)) };
        if !is_read {
            KNOWN.lock().retain(|s| !(s.0..s.1).contains(&at));
            (self.lo, self.hi) = (0, 0);
            return None;
        }
        // SAFETY: filled just now.
        Some(unsafe { out.assume_init() })
    }

    fn text(&mut self, at: usize) -> Option<String> {
        let mut s = String::new();
        for i in 0..96 {
            match self.get::<u8>(at + i)? {
                0 => return (!s.is_empty()).then_some(s),
                c @ 0x20..=0x7e => s.push(c as char),
                _ => return None,
            }
        }
        None
    }
}

/// The same for the parts of VIper that read through something of ours.
#[derive(Default)]
pub struct Reader(RefCell<Mem>);

impl viper::outfit_drawables::Mem for Reader {
    fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.0.borrow_mut().get(at)
    }
}

/// The game's name hash (lower case, `\` as `/`).
pub fn name_hash(s: &str) -> u32 {
    let mut h = 0u32;
    for b in s.bytes() {
        let c = match b {
            b'A'..=b'Z' => b + 32,
            b'\\' => b'/',
            c => c,
        };
        h = h.wrapping_add(c as u32).wrapping_mul(0x401);
        h ^= h >> 6;
    }
    h = h.wrapping_mul(9);
    (h ^ (h >> 11)).wrapping_mul(0x8001)
}

/// A piece of clothing, hair, jewelry, a tattoo or a part of the body, as the game lists it.
#[derive(Clone)]
pub struct Raw {
    pub hash: u32,
    /// The game's name for it, empty if it has none.
    pub name: String,
    /// The first one is the default.
    pub variants: Vec<u32>,
    pub kind: u32,
    /// Part of the body: hair, skin and the like.
    pub body: bool,
    /// Color, material, style: hashes the mod has a word for.
    pub look: Vec<u32>,
    /// The 3D model of its default variant, 0 if that isn't known.
    pub model: u64,
    /// What its print or pattern is taken from, 0 for a plain color.
    #[cfg_attr(not(feature = "watch"), allow(dead_code))]
    pub print: u32,
}

/// A ready-made outfit.
pub struct RawOutfit {
    pub hash: u32,
    pub name: String,
    /// `(piece, variant)`.
    pub items: Vec<(u32, u32)>,
}

/// What [`read`] found.
#[derive(Default)]
pub struct Found {
    pub pieces: Vec<Raw>,
    pub outfits: Vec<RawOutfit>,
    /// The names of styles, where the game has one.
    pub style_names: BTreeMap<u32, String>,
}

/// Calls `f(hash, record address)` for every entry of a table. `None` if it can't be read.
fn entries(m: &mut Mem, global: u32, size: usize, mut f: impl FnMut(u32, usize)) -> Option<()> {
    let t: usize = m.get(game_addr(global))?;
    if m.get::<u8>(t + 0x28)? != 1 {
        return None;
    }
    let records: usize = m.get(t + 0x10)?;
    let n = (m.get::<u32>(t + 0x18)? & 0x0FFF_FFFF) as usize;
    let groups: usize = m.get(t + 0x20)?;
    if !n.is_power_of_two() || n > 0x1_0000 {
        return None;
    }
    for g in 0..n {
        let base = groups + g * 0xD0;
        let ctrl: [u8; 16] = m.get(base)?;
        for i in (0..16).filter(|i| ctrl[*i] < 0x80) {
            let [hash, index]: [u32; 2] = m.get(base + 0x10 + 12 * i)?;
            if (index as usize) < n * 16 {
                f(hash, records + index as usize * size);
            }
        }
    }
    Some(())
}

/// `hash -> record address` of every entry.
fn table(m: &mut Mem, global: u32, size: usize) -> Option<BTreeMap<u32, usize>> {
    let mut out = BTreeMap::new();
    entries(m, global, size, |hash, rec| {
        out.insert(hash, rec);
    })?;
    // A record starts with its hash.
    out.retain(|hash, rec| m.get::<u32>(*rec) == Some(*hash));
    (!out.is_empty()).then_some(out)
}

/// Every kind and whether the game keeps it on through a change of clothes.
fn kinds(m: &mut Mem) -> Option<BTreeMap<u32, bool>> {
    let list: usize = m.get(game_addr(KINDS))?;
    let n = m.get::<u16>(game_addr(KINDS) + 8)? as usize;
    if n == 0 || n > 0x4000 {
        return None;
    }
    (0..n).map(|i| Some((m.get::<u32>(list + i * KIND_SIZE)?, m.get::<u8>(list + i * KIND_SIZE + KIND_KEPT)? != 0))).collect()
}

/// Gives the record of a piece.
type Find<'a> = &'a dyn Fn(&mut Mem, u32) -> Option<usize>;

/// The record a piece inherits from.
fn parent(m: &mut Mem, find: Find, rec: usize) -> Option<usize> {
    m.get::<u32>(rec + PARENT).filter(|h| *h != 0).and_then(|h| find(m, h))
}

/// The piece's kind: its own, or the one it inherits.
fn kind_of(m: &mut Mem, find: Find, rec: usize) -> u32 {
    let mut at = Some(rec);
    for _ in 0..8 {
        let Some(r) = at else { break };
        match m.get::<u32>(r + PIECE_KIND) {
            Some(k) if k != 0 => return k,
            _ => {}
        }
        at = parent(m, find, r);
    }
    0
}

/// What the game says about a piece's color, material and style. A piece inherits what it doesn't say.
fn look(m: &mut Mem, find: Find, rec: usize) -> Vec<u32> {
    let mut seen: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    let kind = kind_of(m, find, rec);
    let mut at = Some(rec);
    for _ in 0..8 {
        let Some(r) = at else { break };
        if kind_of(m, find, r) != kind {
            break;
        }
        let props = m.get::<usize>(r + PROPS).unwrap_or(0);
        let n = m.get::<u16>(r + PROP_COUNT).unwrap_or(0) as usize;
        for i in 0..if n <= 64 { n } else { 0 } {
            let q = props + i * 24;
            let Some(key) = m.get::<u32>(q) else { break };
            if !words::PROPS.contains(&key) || seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let values = m.get::<usize>(q + 16).unwrap_or(0);
            for j in 0..m.get::<u32>(q + 12).unwrap_or(0).min(12) as usize {
                let Some(v) = m.get::<u32>(values + 4 * j) else { break };
                if words::find(v).is_some() && !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        at = parent(m, find, r);
    }
    out
}

/// Model record: the skeleton, and flags of which one marks children.
const MODEL_RIG: usize = 0x128;
const MODEL_FLAGS: usize = 0x296;
/// The skeletons of grown men and women, and of the two main characters.
const ADULT_RIGS: [u32; 4] = [0xB0EC_E884, 0x3AB4_ABB3, 0xDF83_B9AF, 0xB8BD_4666];

/// Whether a model is surely a grown person.
pub fn is_adult(archetype: usize) -> bool {
    let mut m = Mem::default();
    archetype != 0
        && m.get::<u32>(archetype + MODEL_RIG).is_some_and(|r| ADULT_RIGS.contains(&r))
        && m.get::<u8>(archetype + MODEL_FLAGS).is_some_and(|f| f & 1 == 0)
}

/// For tests: the skeleton and the flags of a model.
#[cfg(feature = "watch")]
pub fn rig_of(archetype: usize) -> (u32, u32) {
    let mut m = Mem::default();
    (m.get(archetype + MODEL_RIG).unwrap_or(0), m.get(archetype + MODEL_FLAGS).unwrap_or(0))
}

/// Whether a grown person's model is a woman; `None` for others.
pub fn is_female(archetype: usize) -> Option<bool> {
    let rig = Mem::default().get::<u32>(archetype + MODEL_RIG).filter(|_| archetype != 0)?;
    match rig {
        0xB0EC_E884 | 0xB8BD_4666 => Some(false),
        0x3AB4_ABB3 | 0xDF83_B9AF => Some(true),
        _ => None,
    }
}

/// Whether a model is surely a child.
pub fn is_child(archetype: usize) -> bool {
    archetype != 0 && Mem::default().get::<u8>(archetype + MODEL_FLAGS).is_some_and(|f| f & 1 != 0)
}

/// Pieces that only hold what others inherit: the game never shows them.
const TEMPLATES: [u32; 2] = [0x8D68_149D, 0xDC0F_0754];
/// `(kind, style)`: styles collected pieces got from a parent of another kind (see [`variants`]).
const FOREIGN: [(u32, u32); 9] = [
    (0xB8F8_D0AE, 0xE8CD_DF6B),
    (0x777E_C6EF, 0xC895_831D),
    (0x777E_C6EF, 0x50B5_FAFE),
    (0xBF71_8B3A, 0x1206_FAFD),
    (0x2A7A_13A4, 0x6E40_CCF6),
    (0x4E34_7DC1, 0x0CA9_532A),
    (0x8E88_BCDE, 0xDAFF_4881),
    (0x8E88_BCDE, 0x0CA9_532A),
    (0xC8BC_4E01, 0x6E40_CCF6),
];

impl Raw {
    /// Whether the game can show the piece.
    pub fn shows(&self) -> bool {
        !TEMPLATES.contains(&self.hash)
    }

    /// Takes out the styles that are not the piece's own.
    pub fn own_styles(mut self) -> Self {
        let own: Vec<u32> = self.variants.iter().copied().filter(|v| !FOREIGN.contains(&(self.kind, *v))).collect();
        if !own.is_empty() {
            self.variants = own;
        }
        self
    }
}

/// The styles of a piece, the default first. The game shows only those that the piece has itself. One
/// without any has those of the nearest piece it inherits from. That may be of another kind (genitals
/// from a lower body): then it counts only if there is no other, as the game doesn't show them.
fn variants(m: &mut Mem, find: Find, rec: usize) -> Vec<u32> {
    let (mut all, mut foreign, mut default) = (Vec::new(), Vec::new(), None);
    let kind = kind_of(m, find, rec);
    let mut at = Some(rec);
    for _ in 0..8 {
        let Some(r) = at.filter(|_| all.is_empty() || default.is_none()) else { break };
        if all.is_empty() {
            let list = if kind_of(m, find, r) == kind { &mut all } else { &mut foreign };
            let n = m.get::<u32>(r + VARIANT_COUNT).unwrap_or(0) as usize;
            let p = m.get::<usize>(r + VARIANTS).unwrap_or(0);
            for i in 0..if n <= 256 { n } else { 0 } {
                match m.get::<u32>(p + i * VARIANT_SIZE) {
                    Some(v) if v != 0 && !list.contains(&v) => list.push(v),
                    Some(_) => {}
                    None => break,
                }
            }
        }
        let props = m.get::<usize>(r + PROPS).unwrap_or(0);
        let np = m.get::<u16>(r + PROP_COUNT).unwrap_or(0) as usize;
        if default.is_none() && np <= 64 {
            for i in 0..np {
                let q = props + i * 24;
                if m.get::<u32>(q) == Some(PROP_DEFAULT) && m.get::<u32>(q + 12).unwrap_or(0) != 0 {
                    default = m.get::<usize>(q + 16).and_then(|v| m.get::<u32>(v));
                }
            }
        }
        at = parent(m, find, r);
    }
    if all.is_empty() {
        all = foreign;
    }
    default_first(all, default)
}

/// The styles with the one that is shown if nobody asks for another in front.
fn default_first(mut all: Vec<u32>, default: Option<u32>) -> Vec<u32> {
    let first = default.filter(|d| all.contains(d)).unwrap_or(USUAL_VARIANT);
    if let Some(i) = all.iter().position(|v| *v == first) {
        all[..=i].rotate_right(1);
    }
    all
}

/// The style to ask for so that the game shows a piece: this one if the piece has it, else its
/// default. As long as the piece isn't loaded, there is no telling.
pub fn held_style(hash: u32, style: u32) -> u32 {
    let mut m = Mem::default();
    let rec = if is_known(&mut m) { record(&mut m, hash) } else { None };
    let all = rec.map(|rec| variants(&mut m, &record, rec)).unwrap_or_default();
    if all.contains(&style) {
        style
    } else {
        all.first().copied().unwrap_or(style)
    }
}

/// For tests: who has a style of a piece that is loaded.
#[cfg(feature = "watch")]
pub fn whose_style(hash: u32, style: u32) -> Option<&'static str> {
    let mut m = Mem::default();
    let mut at = record(&mut m, hash)?;
    let mut has_own = false;
    for depth in 0..8 {
        let (n, list) = (m.get::<u32>(at + VARIANT_COUNT)? as usize, m.get::<usize>(at + VARIANTS)?);
        if (0..n.min(256)).any(|i| m.get::<u32>(list + i * VARIANT_SIZE) == Some(style)) {
            return Some(match (depth, has_own) {
                (0, _) => "its own",
                (_, false) => "inherited, it has none",
                (_, true) => "INHERITED, IT HAS OTHERS",
            });
        }
        has_own |= depth == 0 && n > 0;
        let Some(next) = parent(&mut m, &record, at) else { break };
        at = next;
    }
    Some("of nobody")
}

/// For tests: a style a piece inherits although it has others.
#[cfg(feature = "watch")]
pub fn inherited_style(hash: u32) -> Option<u32> {
    let mut m = Mem::default();
    let mut at = record(&mut m, hash)?;
    for _ in 0..8 {
        let (n, list) = (m.get::<u32>(at + VARIANT_COUNT)? as usize, m.get::<usize>(at + VARIANTS)?);
        for i in 0..n.min(256) {
            let style = m.get::<u32>(list + i * VARIANT_SIZE)?;
            if style != 0 && whose_style(hash, style) == Some("INHERITED, IT HAS OTHERS") {
                return Some(style);
            }
        }
        at = parent(&mut m, &record, at)?;
    }
    None
}

/// For tests: all the game has on the pieces it lists, as it is in memory.
#[cfg(feature = "watch")]
pub fn everything() -> Vec<u8> {
    let (mut m, mut out) = (Mem::default(), Vec::new());
    let Some(records) = table(&mut m, PIECES, PIECE_SIZE) else { return out };
    let find: Find = &|_, hash| records.get(&hash).copied();
    let put = |out: &mut Vec<u8>, x: u32| out.extend_from_slice(&x.to_le_bytes());
    for (&hash, &rec) in &records {
        let all = variants(&mut m, find, rec);
        put(&mut out, 0x5049_4543);
        put(&mut out, hash);
        put(&mut out, kind_of(&mut m, find, rec));
        out.extend_from_slice(&m.get::<[u8; PIECE_SIZE]>(rec).unwrap_or([0; PIECE_SIZE]));
        // The styles, and the record of the first one: here or with a parent.
        put(&mut out, all.len() as u32);
        all.iter().for_each(|v| put(&mut out, *v));
        let (mut at, mut shown) = (Some(rec), None);
        for depth in 0..8u32 {
            let Some(r) = at.filter(|_| shown.is_none()) else { break };
            let (n, list) = (m.get::<u32>(r + VARIANT_COUNT).unwrap_or(0), m.get::<usize>(r + VARIANTS).unwrap_or(0));
            for v in (0..n.min(256) as usize).map(|i| list + i * VARIANT_SIZE) {
                if shown.is_none() && !all.is_empty() && m.get::<u32>(v) == all.first().copied() {
                    shown = Some((depth, v));
                }
            }
            at = parent(&mut m, find, r);
        }
        put(&mut out, shown.map_or(99, |s| s.0));
        let style = shown.and_then(|s| m.get::<[u8; VARIANT_SIZE]>(s.1)).unwrap_or([0; VARIANT_SIZE]);
        out.extend_from_slice(&style);
        // What its pointers point to.
        for i in 0..VARIANT_SIZE / 8 {
            let p = usize::from_le_bytes(core::array::from_fn(|k| style[8 * i + k]));
            if KNOWN.lock().iter().any(|s| s.0 <= p && p + 64 <= s.1) {
                put(&mut out, 0x5054_0000 + 8 * i as u32);
                out.extend_from_slice(&m.get::<[u8; 64]>(p).unwrap_or([0; 64]));
            }
        }
        put(&mut out, 0x5052_4F50);
        let (props, n) = (m.get::<usize>(rec + PROPS).unwrap_or(0), m.get::<u16>(rec + PROP_COUNT).unwrap_or(0).min(64));
        put(&mut out, u32::from(n));
        for q in (0..usize::from(n)).map(|i| props + i * 24) {
            out.extend_from_slice(&m.get::<[u8; 24]>(q).unwrap_or([0; 24]));
            let values = m.get::<usize>(q + 16).unwrap_or(0);
            (0..4).for_each(|j| put(&mut out, m.get::<u32>(values + 4 * j).unwrap_or(0)));
        }
    }
    out
}

/// For tests: every place in use in the game's list of pieces, or of outfits: the hash, where its record
/// is, and the number next to that. Sorted.
#[cfg(feature = "watch")]
pub fn slots(of_outfits: bool) -> Vec<[u32; 3]> {
    let (mut m, mut out) = (Mem::default(), Vec::new());
    let mut read = || {
        let t: usize = m.get(game_addr(if of_outfits { OUTFITS } else { PIECES }))?;
        let n = (m.get::<u32>(t + 0x18)? & 0x0FFF_FFFF) as usize;
        let groups: usize = m.get(t + 0x20)?;
        for g in 0..if n.is_power_of_two() && n <= 0x1_0000 { n } else { 0 } {
            let b: [u32; 52] = m.get(groups + g * 0xD0)?;
            out.extend((0..16).filter(|i| b[i / 4] >> (8 * (i % 4)) & 0x80 == 0).map(|i| [b[4 + 3 * i], b[5 + 3 * i], b[6 + 3 * i]]));
        }
        Some(())
    };
    let is_whole = read().is_some();
    if !is_whole {
        out.clear();
    }
    out.sort_unstable();
    out
}

/// For tests: one piece the way [`read`] has it, without the game's name for it, and three numbers of its
/// record: the piece it is made from, its palette and its color.
#[cfg(feature = "watch")]
pub fn one(hash: u32, kept: &BTreeMap<u32, bool>) -> Option<(Raw, [u32; 3])> {
    let (mut m, find) = (Mem::default(), &record as Find);
    let rec = record(&mut m, hash)?;
    let variants = variants(&mut m, find, rec);
    let kind = kind_of(&mut m, find, rec);
    let model = variants.first().and_then(|v| model(&mut m, find, rec, *v)).unwrap_or(0);
    let (look, print) = (look(&mut m, find, rec), m.get::<u32>(rec + PRINT).unwrap_or(0));
    let more = [PARENT, 0x1C, 0x20].map(|at| m.get::<u32>(rec + at).unwrap_or(0));
    let body = kept.get(&kind).copied().unwrap_or(false);
    Some((Raw { hash, name: String::new(), variants, kind, body, look, model, print }, more))
}

/// For tests: the kinds, for [`one`].
#[cfg(feature = "watch")]
pub fn kept_kinds() -> BTreeMap<u32, bool> {
    kinds(&mut Mem::default()).unwrap_or_default()
}

/// For tests: the pieces of an outfit with their styles. `place` is from [`slots`].
#[cfg(feature = "watch")]
pub fn outfit_at(place: u32, hash: u32) -> Option<Vec<[u32; 2]>> {
    let mut m = Mem::default();
    let t: usize = m.get(game_addr(OUTFITS))?;
    let rec = m.get::<usize>(t + 0x10)? + place as usize * OUTFIT_SIZE;
    let n = m.get::<u32>(rec + OUTFIT_COUNT).filter(|n| *n <= 128)? as usize;
    let list: usize = m.get(rec + OUTFIT_ITEMS)?;
    (m.get::<u32>(rec)? == hash).then(|| (0..n).map_while(|i| m.get(list + 8 * i)).collect())
}

/// For tests: the entries of a model's list of sets as they are.
#[cfg(feature = "watch")]
pub fn raw_set_list(at: usize) -> Vec<[u32; 8]> {
    let mut m = Mem::default();
    let n = m.get::<u32>(at + 4).filter(|_| at != 0).unwrap_or(0).min(4096) as usize;
    let Some(p) = m.get::<usize>(at + 8) else { return Vec::new() };
    (0..n).map_while(|i| m.get(p + i * 0x20)).collect()
}

/// Whether the game's tables are where this expects them.
fn is_known(m: &mut Mem) -> bool {
    SITES.iter().all(|(rva, want)| m.get::<[u8; 7]>(game_addr(*rva)) == Some(*want))
}

/// The model of a piece in this style, or in another one if that has none of its own. A style can be
/// a parent's; its nearest record counts.
fn model(m: &mut Mem, find: Find, rec: usize, style: u32) -> Option<u64> {
    let (mut at, mut any) = (Some(rec), None);
    for _ in 0..8 {
        let Some(r) = at else { break };
        let n = m.get::<u32>(r + VARIANT_COUNT)? as usize;
        let list: usize = m.get(r + VARIANTS)?;
        for v in (0..if n <= 256 { n } else { 0 }).map(|i| list + i * VARIANT_SIZE) {
            let model = m.get::<u64>(v + VARIANT_MODEL).filter(|x| *x != 0);
            if model.is_some() && m.get::<u32>(v) == Some(style) {
                return model;
            }
            any = any.or(model);
        }
        at = parent(m, find, r);
    }
    any
}

/// Whether the game's code at `rva` starts with `want`.
pub fn code_is<const N: usize>(rva: u32, want: &[u8; N]) -> bool {
    Mem::default().get::<[u8; N]>(game_addr(rva)) == Some(*want)
}

/// Whether the function at `rva` is the one that starts with `want`, for calling it. Larp More Better
/// puts code of its own in place of a few functions, which does the same: then there is a jump to it.
pub fn is_callable<const N: usize>(rva: u32, want: &[u8; N]) -> bool {
    code_is(rva, want) || leads_to_code(&mut Mem::default(), game_addr(rva))
}

/// Whether the code at `at` is a jump to other code.
fn leads_to_code(m: &mut Mem, at: usize) -> bool {
    let far = |by: [u8; 4], len: usize| at.wrapping_add(len).wrapping_add_signed(i32::from_le_bytes(by) as isize);
    let to = match m.get::<[u8; 6]>(at) {
        Some([0xE9, a, b, c, d, _]) => far([a, b, c, d], 5),
        Some([0xFF, 0x25, a, b, c, d]) => m.get(far([a, b, c, d], 6)).unwrap_or(0),
        _ => return false,
    };
    sys::query(to).is_some_and(|r| r.executable())
}

/// A sum of `N` bytes of the game's code (64-bit FNV-1a), for what is too long to write down here.
pub fn code_sum<const N: usize>(rva: u32) -> Option<u64> {
    let code = Mem::default().get::<[u8; N]>(game_addr(rva))?;
    Some(code.iter().fold(0xCBF2_9CE4_8422_2325, |sum, b| (sum ^ *b as u64).wrapping_mul(0x0100_0000_01B3)))
}

/// The sets of one model that the game uses, from its list at `at`, each with the outfit it puts on. Of
/// somebody the game never sends out on the street it uses none; then all of them count, because their
/// clothes load just the same.
pub fn set_list(at: usize) -> Vec<(u32, u32)> {
    const SIZE: usize = 0x20;
    const USED: usize = 0x18;
    let mut m = Mem::default();
    let n = m.get::<u32>(at + 4).filter(|_| at != 0).unwrap_or(0) as usize;
    let Some(p) = m.get::<usize>(at + 8).filter(|_| n <= 4096) else { return Vec::new() };
    let all = (0..n).map_while(|i| Some((m.get::<[u32; 2]>(p + i * SIZE)?, m.get::<u8>(p + i * SIZE + USED)? != 0)));
    let all: Vec<([u32; 2], bool)> = all.filter(|s| s.0[0] != 0).collect();
    let is_used = all.iter().any(|s| s.1);
    all.into_iter().filter(|s| s.1 || !is_used).map(|([set, outfit], _)| (set, outfit)).collect()
}

/// A number in the game's memory, if there is any at that place.
pub fn number(at: usize) -> Option<i32> {
    Mem::default().get(at)
}

/// The kinds that a kind pushes off, and the address of that list. The table is sorted by kind.
pub fn pushes(kind: u32) -> Option<(usize, Vec<u32>)> {
    let mut m = Mem::default();
    let kinds: usize = m.get(game_addr(KINDS))?;
    let (mut from, mut to) = (0, m.get::<u16>(game_addr(KINDS) + 8)? as usize);
    while from < to {
        let mid = from.midpoint(to);
        let rec = kinds + mid * KIND_SIZE;
        match m.get::<u32>(rec)?.cmp(&kind) {
            Ordering::Less => from = mid + 1,
            Ordering::Greater => to = mid,
            Ordering::Equal => {
                let n = m.get::<u32>(rec + KIND_PUSHES).filter(|n| *n <= KIND_LIST_MOST)? as usize;
                let list: usize = m.get(rec + KIND_LIST)?;
                return Some((list, (0..n).map(|i| m.get(list + i * 4)).collect::<Option<_>>()?));
            }
        }
    }
    None
}

/// Changes a number in the game's memory, if it is still the one that is expected there.
pub fn set_number(at: usize, from: u32, to: u32) -> bool {
    let is_ours = at % 4 == 0 && Mem::default().get::<u32>(at) == Some(from);
    if !is_ours || !sys::query(at).is_some_and(|r| r.writable()) {
        return false;
    }
    // SAFETY: a whole number in memory that was just found to be there and writable. The game's other
    // threads only read it, as one piece.
    unsafe { AtomicU32::from_ptr(at as *mut u32) }.compare_exchange(from, to, AtomicOrdering::Relaxed, AtomicOrdering::Relaxed).is_ok()
}

/// Where a ped's look counts its pieces and where they are: three to a block.
const LOOK_COUNT: usize = 0x160;
const LOOK_BLOCKS: usize = 0x168;
const LOOK_BLOCK: usize = 3;
const LOOK_ENTRY: usize = 0x28;
const LOOK_MOST: u32 = 512;
/// Of each piece, the place of its hash, and how far into its files its key can be.
const LOOK_HASH: usize = 0x50;
const LOOK_KEY: usize = 0x20;

/// Every piece of a ped's look, with its style if that can be told. The layout is from Kerosene
/// (MIT, https://github.com/ACDevkit/Kerosene).
pub fn all_on(at: usize) -> Option<Vec<(u32, Option<u32>)>> {
    let mut m = Mem::default();
    let n = m.get::<u32>(at + LOOK_COUNT).filter(|n| at != 0 && *n <= LOOK_MOST)? as usize;
    let mut piece = |i: usize| {
        let block: usize = m.get(at + LOOK_BLOCKS + i / LOOK_BLOCK * 8)?;
        let [piece, files]: [usize; 2] = m.get(block + i % LOOK_BLOCK * LOOK_ENTRY)?;
        let hash: u32 = m.get(piece + LOOK_HASH)?;
        // The key has the hash, the style and a last byte that every key has.
        let mut key = |o: usize| m.get::<[u32; 3]>(files + o).filter(|k| k[0] == hash && k[2] >> 24 == 0xFF);
        Some((hash, (0..=LOOK_KEY).step_by(4).find_map(&mut key).map(|k| k[1])))
    };
    (0..n).map(&mut piece).collect()
}

/// Where a ped's look counts the outfits it is made of, and where they are. The game takes no more once there are
/// [`QUEUE_MOST`].
const LOOK_QUEUE: usize = 0x154;
const LOOK_QUEUED: usize = 0x158;
pub const QUEUE_MOST: usize = 24;
/// Of each, what sort it is, in the low four bits: 1 is a single piece that the game put on top.
const QUEUED_SORT: usize = 0x3E8;

/// The sorts of the outfits a ped's look is made of, `None` for one that can't be read.
pub fn queue(at: usize) -> Option<Vec<Option<u8>>> {
    let mut m = Mem::default();
    let n = m.get::<u32>(at + LOOK_QUEUE).filter(|n| at != 0 && *n as usize <= QUEUE_MOST * 2)? as usize;
    let list: usize = m.get(at + LOOK_QUEUED)?;
    Some((0..n).map(|i| m.get::<usize>(list + i * 8).and_then(|one| m.get::<u8>(one + QUEUED_SORT)).map(|s| s & 0xF)).collect())
}

/// Style record: what is drawn, and the parts of the body that are left out under it.
const VARIANT_MODEL: usize = 0x08;
const VARIANT_HIDES: usize = 0x60;
const VARIANT_HIDE_COUNT: usize = 0x68;

/// The parts of the body under a piece, which the game leaves out: `(part of the skin, one bit for
/// each bit of it)`.
pub type Hides = Vec<(u32, [u8; 32])>;

/// A piece's record. The table is looked through from where the hash should be.
fn record(m: &mut Mem, hash: u32) -> Option<usize> {
    let t: usize = m.get(game_addr(PIECES))?;
    if m.get::<u8>(t + 0x28)? != 1 {
        return None;
    }
    let records: usize = m.get(t + 0x10)?;
    let n = (m.get::<u32>(t + 0x18)? & 0x0FFF_FFFF) as usize;
    let groups: usize = m.get(t + 0x20)?;
    if !n.is_power_of_two() || n > 0x1_0000 {
        return None;
    }
    for g in 0..n {
        let base = groups + (((hash >> 7) as usize + g) & (n - 1)) * 0xD0;
        let ctrl: [u8; 16] = m.get(base)?;
        for i in (0..16).filter(|i| ctrl[*i] < 0x80) {
            let [key, index]: [u32; 2] = m.get(base + 0x10 + 12 * i)?;
            if key == hash {
                let rec = records + index as usize * PIECE_SIZE;
                return ((index as usize) < n * 16 && m.get::<u32>(rec)? == hash).then_some(rec);
            }
        }
    }
    None
}

/// What kind of piece each of these is; `None` for one the game doesn't list now.
pub fn kinds_of(hashes: &[u32]) -> Vec<Option<u32>> {
    let mut m = Mem::default();
    if !is_known(&mut m) {
        return hashes.iter().map(|_| None).collect();
    }
    let mut kind = |hash: &u32| {
        let rec = record(&mut m, *hash)?;
        Some(kind_of(&mut m, &record, rec)).filter(|k| *k != 0)
    };
    hashes.iter().map(&mut kind).collect()
}

/// The model each of these pieces has in its style; `None` for one that has none, or isn't there now.
pub fn models_of(items: &[[u32; 2]]) -> Vec<Option<u64>> {
    let mut m = Mem::default();
    if !is_known(&mut m) {
        return items.iter().map(|_| None).collect();
    }
    let mut model_of = |i: &[u32; 2]| {
        let rec = record(&mut m, i[0])?;
        model(&mut m, &record, rec, i[1])
    };
    items.iter().map(&mut model_of).collect()
}

/// How deep outfits can be in each other.
const NESTED: usize = 4;

/// The pieces of an outfit the game lists now, each with its style. An outfit can be made of others.
pub fn outfit(hash: u32) -> Option<Vec<[u32; 2]>> {
    let mut m = Mem::default();
    if !is_known(&mut m) {
        return None;
    }
    let all = table(&mut m, OUTFITS, OUTFIT_SIZE)?;
    let mut items = Vec::new();
    unfold(&mut m, &all, hash, NESTED, &mut items)?;
    Some(items)
}

/// Adds what is in an outfit to `items`; `None` if the game doesn't list it.
fn unfold(m: &mut Mem, all: &BTreeMap<u32, usize>, hash: u32, deep: usize, items: &mut Vec<[u32; 2]>) -> Option<()> {
    let rec = *all.get(&hash)?;
    let n = m.get::<u32>(rec + OUTFIT_COUNT).filter(|n| *n <= 128)? as usize;
    let list: usize = m.get(rec + OUTFIT_ITEMS)?;
    for i in 0..n {
        let item: [u32; 2] = m.get(list + 8 * i)?;
        if deep == 0 || unfold(m, all, item[0], deep - 1, items).is_none() {
            items.push(item);
        }
    }
    Some(())
}

/// What a style of a piece leaves out of the body; `None` if there is nothing to draw for it. Found
/// by KucaMeow's Appearance Menu (GPL-3.0-or-later).
pub fn shape(hash: u32, style: u32) -> Option<Hides> {
    let mut m = Mem::default();
    if !is_known(&mut m) {
        return None;
    }
    let (mut at, mut any) = (hash, None);
    // A style can be the parent's; its nearest record counts. One without a shape of its own has
    // that of another style.
    let mut found = None;
    for _ in 0..8 {
        let Some(rec) = record(&mut m, at) else { break };
        let n = m.get::<u32>(rec + VARIANT_COUNT)? as usize;
        let list: usize = m.get(rec + VARIANTS)?;
        for v in (0..if n <= 256 { n } else { 0 }).map(|i| list + i * VARIANT_SIZE) {
            if m.get::<u64>(v + VARIANT_MODEL)? != 0 {
                any = any.or(Some(v));
                found = found.or((m.get::<u32>(v)? == style).then_some(v));
            }
        }
        let Some(parent) = m.get::<u32>(rec + PARENT).filter(|h| *h != 0 && found.is_none()) else { break };
        at = parent;
    }
    let v = found.or(any)?;
    let (hides, n) = (m.get::<usize>(v + VARIANT_HIDES)?, m.get::<u16>(v + VARIANT_HIDE_COUNT)?);
    Some((0..usize::from(n.min(32))).filter_map(|i| Some((m.get(hides + 36 * i)?, m.get(hides + 36 * i + 4)?))).collect())
}

/// Whether the game lists all of these pieces now.
pub fn lists(hashes: &[u32]) -> bool {
    let mut missing = hashes.to_vec();
    let read = entries(&mut Mem::default(), PIECES, PIECE_SIZE, |hash, _| missing.retain(|h| *h != hash));
    read.is_some() && missing.is_empty()
}

/// Reads the whole list. `Err` says why it can't be read (yet).
pub fn read() -> Result<Found, &'static str> {
    let mut m = Mem::default();
    if !is_known(&mut m) {
        return Err("this version of the game is not supported yet");
    }
    let records = table(&mut m, PIECES, PIECE_SIZE).ok_or("the game's clothing list is not loaded yet")?;
    let sets = table(&mut m, OUTFITS, OUTFIT_SIZE).ok_or("the game's outfit list is not loaded yet")?;
    let kept = kinds(&mut m).ok_or("the game's clothing kinds are not loaded yet")?;

    let find: Find = &|_, hash| records.get(&hash).copied();
    let mut pieces: Vec<Raw> = Vec::with_capacity(records.len());
    for (&hash, &rec) in &records {
        let variants = variants(&mut m, find, rec);
        // No style: nothing to wear (an entry others inherit from).
        if variants.is_empty() {
            continue;
        }
        let kind = kind_of(&mut m, find, rec);
        let look = look(&mut m, find, rec);
        let body = kept.get(&kind).copied().unwrap_or(false);
        let model = model(&mut m, find, rec, variants[0]).unwrap_or(0);
        let print = m.get::<u32>(rec + PRINT).unwrap_or(0);
        pieces.push(Raw { hash, name: String::new(), variants, kind, body, look, model, print });
    }
    let mut outfits: Vec<RawOutfit> = Vec::with_capacity(sets.len());
    for (hash, rec) in sets {
        let count = m.get::<u32>(rec + OUTFIT_COUNT).unwrap_or(0) as usize;
        let list = m.get::<usize>(rec + OUTFIT_ITEMS).unwrap_or(0);
        if !(1..=64).contains(&count) {
            continue;
        }
        let items: Option<Vec<(u32, u32)>> = (0..count).map(|i| m.get::<[u32; 2]>(list + 8 * i).map(|[h, v]| (h, v))).collect();
        if let Some(items) = items {
            outfits.push(RawOutfit { hash, name: String::new(), items });
        }
    }

    let mut wanted: BTreeMap<u32, String> = BTreeMap::new();
    for p in &pieces {
        wanted.insert(p.hash, String::new());
        wanted.extend(p.variants.iter().map(|v| (*v, String::new())));
    }
    wanted.extend(outfits.iter().map(|o| (o.hash, String::new())));
    names(&mut m, &mut wanted).ok_or("the game's names are not loaded yet")?;
    for p in &mut pieces {
        p.name = wanted.remove(&p.hash).unwrap_or_default();
    }
    for o in &mut outfits {
        o.name = wanted.remove(&o.hash).unwrap_or_default();
    }
    wanted.retain(|_, name| !name.is_empty());
    // A parachute and a phone are worn too, but not clothes.
    pieces.retain(|p| p.shows() && !p.name.contains("PARACHUTE") && !p.name.starts_with("GARMENT_PHONE"));
    Ok(Found { pieces, outfits, style_names: wanted })
}

/// Fills in the names the game has for these hashes.
fn names(m: &mut Mem, wanted: &mut BTreeMap<u32, String>) -> Option<()> {
    let dict: usize = m.get(game_addr(NAMES))?;
    let n = (m.get::<u32>(dict + 0x10)? & 0x0FFF_FFFF) as usize;
    let groups: usize = m.get(dict + 0x18)?;
    if !n.is_power_of_two() || n > 0x10_0000 {
        return None;
    }
    for g in 0..n {
        let base = groups + g * 0x110;
        let ctrl: [u8; 16] = m.get(base)?;
        for i in (0..16).filter(|i| ctrl[*i] < 0x80) {
            let slot = base + 0x10 + 16 * i;
            let Some(hash) = m.get::<u32>(slot) else { continue };
            let Some(w) = wanted.get_mut(&hash).filter(|w| w.is_empty()) else { continue };
            let Some(at) = m.get::<usize>(slot + 8) else { continue };
            // The text must hash to the entry it is filed under.
            if let Some(name) = m.text(at).filter(|s| name_hash(s) == hash) {
                *w = name;
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::boxed::Box;

    fn raw(hash: u32, kind: u32, variants: &[u32]) -> Raw {
        Raw { hash, name: String::new(), variants: variants.to_vec(), kind, body: false, look: Vec::new(), model: 0, print: 0 }
    }

    #[test]
    fn hashes_names_like_the_game() {
        assert_eq!(name_hash("male"), words::MALE);
        assert_eq!(name_hash("FEMALE"), words::FEMALE);
        assert_eq!(name_hash("a\\B"), name_hash("a/b"));
    }

    #[test]
    fn known_memory_grows_together() {
        let mut known = Vec::from([(100, 200), (300, 400), (600, 700)]);
        learn(&mut known, (200, 300));
        assert_eq!(known, [(600, 700), (100, 400)]);
        learn(&mut known, (50, 650));
        assert_eq!(known, [(50, 700)]);
        learn(&mut known, (60, 70));
        assert_eq!(known, [(50, 700)]);
        (0..2 * KNOWN_MOST).for_each(|i| learn(&mut known, (1_000 + 10 * i, 1_005 + 10 * i)));
        assert_eq!((known.len(), known.last()), (KNOWN_MOST, Some(&(1_630, 1_635))), "the oldest go");
    }

    #[test]
    fn foreign_styles_go_unless_there_are_no_others() {
        let (kind, foreign) = FOREIGN[0];
        assert_eq!(raw(1, kind, &[foreign, 5]).own_styles().variants, [5]);
        assert_eq!(raw(1, kind, &[foreign]).own_styles().variants, [foreign]);
        assert_eq!(raw(1, 9, &[foreign, 5]).own_styles().variants, [foreign, 5]);
    }

    /// A piece in memory the way the game has it.
    struct Made {
        hash: u32,
        parent: u32,
        kind: u32,
        styles: &'static [u32],
        default: Option<u32>,
    }

    /// The styles of the first of these pieces.
    fn styles_of(pieces: &[Made]) -> Vec<u32> {
        let mut kept: Vec<Box<[u64]>> = Vec::new();
        let mut room = |bytes: usize| {
            kept.push(alloc::vec![0u64; bytes.div_ceil(8) + 1].into_boxed_slice());
            kept.last_mut().unwrap().as_mut_ptr() as usize
        };
        // SAFETY: every address is in a block made for it, which `kept` holds on to.
        fn put<T>(at: usize, value: T) {
            unsafe { (at as *mut T).write_unaligned(value) }
        }
        let mut at = BTreeMap::new();
        for p in pieces {
            let (rec, list) = (room(PIECE_SIZE), room(VARIANT_SIZE * p.styles.len()));
            put(rec, p.hash);
            put(rec + PARENT, p.parent);
            put(rec + PIECE_KIND, p.kind);
            put(rec + VARIANT_COUNT, p.styles.len() as u32);
            put(rec + VARIANTS, list);
            p.styles.iter().enumerate().for_each(|(i, style)| put(list + i * VARIANT_SIZE, *style));
            if let Some(default) = p.default {
                let (prop, value) = (room(24), room(4));
                put(value, default);
                put(prop, PROP_DEFAULT);
                put(prop + 12, 1u32);
                put(prop + 16, value);
                put(rec + PROPS, prop);
                put(rec + PROP_COUNT, 1u16);
            }
            at.insert(p.hash, rec);
        }
        let mut m = Mem { lo: 0x1_0000, hi: 0x7FFF_FFFE_0000 };
        variants(&mut m, &|_, hash| at.get(&hash).copied(), at[&pieces[0].hash])
    }

    #[test]
    fn the_game_shows_only_the_styles_a_piece_has_itself() {
        let made = |hash, parent, kind, styles, default| Made { hash, parent, kind, styles, default };
        // A jacket of an NPC: the piece it inherits from has the usual style, but it has another one.
        let jacket = [made(1, 2, 9, &[7], None), made(2, 0, 9, &[USUAL_VARIANT], None)];
        assert_eq!(styles_of(&jacket), [7]);
        // The usual style comes first, unless the piece or one it inherits from says otherwise.
        assert_eq!(styles_of(&[made(1, 0, 9, &[7, 8, USUAL_VARIANT, 8], None)]), [USUAL_VARIANT, 7, 8]);
        assert_eq!(styles_of(&[made(1, 0, 9, &[7, 8, USUAL_VARIANT], Some(8))]), [8, 7, USUAL_VARIANT]);
        assert_eq!(styles_of(&[made(1, 2, 0, &[7, USUAL_VARIANT], None), made(2, 0, 9, &[5], Some(7))]), [7, USUAL_VARIANT]);
        assert_eq!(styles_of(&[made(1, 2, 9, &[7, 8], None), made(2, 0, 9, &[5], Some(5))]), [7, 8]);
        // One without any has those of the nearest, and those of another kind only if there is no other.
        assert_eq!(styles_of(&[made(1, 2, 0, &[], None), made(2, 3, 9, &[5, 6], None), made(3, 0, 9, &[4], Some(6))]), [6, 5]);
        assert_eq!(styles_of(&[made(1, 2, 9, &[], None), made(2, 3, 8, &[5], None), made(3, 0, 9, &[4], None)]), [4]);
        assert_eq!(styles_of(&[made(1, 2, 9, &[], None), made(2, 0, 8, &[5], None)]), [5]);
        assert!(styles_of(&[made(1, 0, 9, &[], None)]).is_empty());
    }

    #[test]
    fn templates_are_not_shown() {
        assert!(!raw(TEMPLATES[0], 1, &[1]).shows() && raw(1, 1, &[1]).shows());
    }
}
