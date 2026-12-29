//! Clothes that only come with NPCs. The game lists a piece only while a clothing set that has it is
//! loaded, so putting one on starts with loading its set.
//!
//! [`index`] reads VIper's own list of those pieces and the set each one comes with (the
//! `viper-npc-index` crate); [`start`], [`ready`] and [`stop`] load a set and let go of it. The game
//! functions used are compared with the expected bytes before any is called.
//!
//! The game stopped itself when another mod gave a dozen sets back and asked for them in one moment
//! (the notes of ExtendedShops, https://github.com/iMex6K/ExtendedShops). So everything goes over
//! one [`Desk`], where a moment is for one or the other, and nothing is rushed.
//!
//! The set loading is from KucaMeow's Appearance Menu (GPL-3.0-or-later,
//! https://github.com/viper-mods/mod-appearance-menu).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use viper::{Model, ScriptHandle};
use viper_rt::command::{self as raw, Args};
use viper_rt::engine;
use viper_rt::layout::game as cmd;
use viper_rt::link::game_addr;
use viper_rt::sys::{self, Mutex};

use crate::catalog::{self, Raw};

/// `(Key* out, u32 model id, u32 set)`: the key a set is asked for by.
const KEY_OF: (u32, [u8; 16]) =
    (0x0075_E940, [0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xff, 0x44]);
/// The model request, which takes a set's key.
const REQUEST: (u32, [u8; 16]) =
    (0x007A_0F90, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38]);
/// `Archetype* (u64 model, u32* id, u8 0)`.
const ARCHETYPE: (u32, [u8; 16]) =
    (0x000B_F810, [0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xc9, 0x74, 0x4b, 0x44, 0x8b, 0x15, 0xb4, 0x64, 0x61, 0x07]);

/// The game's list of a model's sets, by the model's hash.
const LIST_OF: (u32, [u8; 16]) =
    (0x00FB_4C70, [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x3d, 0xc2, 0x49, 0x8f, 0x06, 0x48, 0x85]);

/// A set's key, as the game keeps it (12 bytes).
#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct Key([u32; 4]);

/// How long after a set was given back it can be asked for again.
const APART_MS: u64 = 250;
/// How many sets are asked for in one moment.
const AT_ONCE: usize = 4;
/// How often the game may refuse one, and the time in between.
const TRIES: u8 = 4;
const RETRY_MS: u64 = 250;
/// A set that isn't loaded after this long never will be: the game let go of it.
const STALE_MS: u64 = 2_500;
/// Nothing is asked for at first: the copy of the mod that ran before this one may have given back
/// its sets just now.
const QUIET_MS: u64 = 1_000;

/// The set a piece comes with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub model: Model,
    pub set: u32,
}

fn supported() -> bool {
    [KEY_OF, REQUEST].iter().all(|(rva, want)| catalog::code_is(*rva, want))
}

fn key_for(model: Model, set: u32) -> Option<(u32, Key)> {
    let id = engine::lookup_model(model.hash())?.id;
    let mut key = Key::default();
    // SAFETY: the function's first bytes were checked; it fills 12 bytes of our own block.
    let f: extern "C" fn(*mut Key, u32, u32) -> usize = unsafe { core::mem::transmute(game_addr(KEY_OF.0)) };
    f(&mut key, id, set);
    (key.0[0] != 0).then_some((id, key))
}

fn request(id: u32, key: &Key) -> u16 {
    #[repr(C, align(16))]
    struct Zero([u8; 16]);
    type F = extern "C" fn(*mut u16, *const u32, *const Key, *const u32, u8, u8, u8, *const Zero);
    // SAFETY: checked as above; the call is the one VIper makes for a model, with a key.
    let f: F = unsafe { core::mem::transmute(game_addr(REQUEST.0)) };
    let (mut word, zero, extra) = (0u16, 0u32, Zero([0; 16]));
    // The last flag asks for the clothes too; VIper's own model request leaves it off.
    f(&mut word, &id, key, &zero, cmd::model_request::FLAGS_SCRIPT, 1, 1, &extra);
    word
}

/// A set that was asked for, to be kept until [`stop`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u32);

/// What the game calls a request, and when it was made.
#[derive(Clone, Copy, Debug)]
struct Request {
    word: u16,
    since: u64,
}

impl Request {
    /// The game let go of it, or will never load it.
    fn is_dead(self, now: u64, is_loaded: impl Fn(u16) -> bool) -> bool {
        now >= self.since + STALE_MS && !is_loaded(self.word)
    }
}

/// A set somebody wants. Asked for one that is loaded already, the game would hand out the same
/// request again, and giving that back once ends it for everyone.
struct Order {
    ticket: Ticket,
    of: Source,
    holders: u16,
    /// `None` until the game was asked.
    got: Option<Request>,
    /// How often it refused, and when it can be asked again.
    refused: u8,
    next: u64,
}

/// Where sets are asked for and given back. A moment is what happens between two calls of
/// [`turn`](Desk::turn), which is less than one tick of the mod.
struct Desk {
    made: u32,
    orders: Vec<Order>,
    /// What nobody wants any more, or what is no good.
    leaving: Vec<(Source, Request, bool)>,
    /// What was given back lately, and when.
    left: Vec<(Source, u64)>,
    /// When the first moment was. 0: it is still to come.
    began: u64,
    /// How many sets were asked for in this moment, and whether one was given back.
    asks: usize,
    gave: bool,
}

impl Desk {
    const fn new() -> Desk {
        Desk { made: 0, orders: Vec::new(), leaving: Vec::new(), left: Vec::new(), began: 0, asks: 0, gave: false }
    }

    fn order(&self, t: Ticket) -> Option<&Order> {
        self.orders.iter().find(|o| o.ticket == t)
    }

    fn start(&mut self, now: u64, of: Source, is_loaded: impl Fn(u16) -> bool) -> Ticket {
        if let Some(o) = self.orders.iter_mut().find(|o| o.of == of) {
            if o.refused < TRIES && !o.got.is_some_and(|r| r.is_dead(now, &is_loaded)) {
                o.holders += 1;
                return o.ticket;
            }
            let ticket = o.ticket;
            self.end(ticket);
        }
        // Not given back yet, so it only stays.
        let is_good = |l: &(Source, Request, bool)| l.0 == of && l.2 && !l.1.is_dead(now, &is_loaded);
        let got = self.leaving.iter().position(is_good).map(|i| self.leaving.remove(i).1);
        self.made += 1;
        self.orders.push(Order { ticket: Ticket(self.made), of, holders: 1, got, refused: 0, next: 0 });
        Ticket(self.made)
    }

    fn stop(&mut self, t: Ticket) {
        let Some(i) = self.orders.iter().position(|o| o.ticket == t) else { return };
        self.orders[i].holders -= 1;
        if self.orders[i].holders == 0 {
            let o = self.orders.remove(i);
            self.leaving.extend(o.got.map(|r| (o.of, r, true)));
        }
    }

    /// For everyone. Somebody may wait for a better one, so it goes before the others.
    fn end(&mut self, t: Ticket) {
        let Some(i) = self.orders.iter().position(|o| o.ticket == t) else { return };
        let o = self.orders.remove(i);
        if let Some(r) = o.got {
            self.leaving.insert(0, (o.of, r, false));
        }
    }

    /// Asks `game` for what can be asked for in this moment.
    fn ask(&mut self, now: u64, mut game: impl FnMut(Source) -> Option<u16>) {
        if self.gave || self.began == 0 || now < self.began + QUIET_MS {
            return;
        }
        self.left.retain(|l| now < l.1 + APART_MS);
        for o in self.orders.iter_mut().filter(|o| o.got.is_none() && o.refused < TRIES && o.next <= now) {
            let is_in_use = self.leaving.iter().any(|l| l.0 == o.of) || self.left.iter().any(|l| l.0 == o.of);
            if is_in_use {
                continue;
            }
            if self.asks == AT_ONCE {
                break;
            }
            self.asks += 1;
            o.got = game(o.of).map(|word| Request { word, since: now });
            if o.got.is_none() {
                (o.refused, o.next) = (o.refused + 1, now + RETRY_MS);
            }
        }
    }

    /// The next moment.
    fn turn(&mut self, now: u64, game: impl FnMut(Source) -> Option<u16>, give_back: impl FnOnce(u16)) {
        if self.began == 0 {
            self.began = now;
        }
        let was_asked = core::mem::take(&mut self.asks) > 0;
        self.gave = false;
        self.ask(now, game);
        if was_asked || self.asks > 0 || self.leaving.is_empty() {
            return;
        }
        let (of, r, _) = self.leaving.remove(0);
        give_back(r.word);
        self.left.push((of, now));
        self.gave = true;
    }
}

static DESK: Mutex<Desk> = Mutex::new(Desk::new());

fn ask_game(s: Source) -> Option<u16> {
    let (id, key) = key_for(s.model, s.set)?;
    Some(request(id, &key)).filter(|word| word & cmd::model_request::INDEX_MASK != 0)
}

/// Asks the game for a set, or will in a moment. `None` if that isn't possible here.
pub fn start(s: Source) -> Option<Ticket> {
    supported().then(|| {
        let (now, mut desk) = (sys::now_ms(), DESK.lock());
        let ticket = desk.start(now, s, engine::model_request_loaded);
        desk.ask(now, ask_game);
        ticket
    })
}

/// Once in every tick of the mod.
pub fn tick() {
    DESK.lock().turn(sys::now_ms(), ask_game, engine::release_model_request);
}

pub fn ready(t: Ticket) -> bool {
    let word = DESK.lock().order(t).and_then(|o| o.got).map(|r| r.word);
    word.is_some_and(engine::model_request_loaded)
}

/// The game doesn't give it out, so there is nothing to wait for.
pub fn is_refused(t: Ticket) -> bool {
    DESK.lock().order(t).is_none_or(|o| o.refused >= TRIES)
}

/// Whether it was asked for so long ago that it has to be there.
pub fn is_old(t: Ticket) -> bool {
    let since = DESK.lock().order(t).and_then(|o| o.got).map(|r| r.since);
    since.is_some_and(|since| sys::now_ms() >= since + STALE_MS)
}

/// How often it is held.
pub fn holders(t: Ticket) -> u16 {
    DESK.lock().order(t).map_or(0, |o| o.holders)
}

/// The game gets it back soon, unless somebody else holds it.
pub fn stop(t: Ticket) {
    DESK.lock().stop(t);
}

/// The same whoever holds it: one that is loaded without its pieces stays so for as long as anyone
/// does.
pub fn end(t: Ticket) {
    DESK.lock().end(t);
}

/// The mod goes away and has no later: gives everything back at once, except the sets of what is
/// `worn`. Those stay with the game, and the next copy gets the same requests when it asks.
pub fn release(worn: &[Ticket]) {
    let desk = core::mem::replace(&mut *DESK.lock(), Desk::new());
    if desk.asks > 0 {
        // Never in the moment that asked for one: they all stay with the game.
        return;
    }
    let unused = desk.orders.iter().filter(|o| !worn.contains(&o.ticket)).filter_map(|o| o.got);
    unused.chain(desk.leaving.iter().map(|l| l.1)).for_each(|r| engine::release_model_request(r.word));
}

/// The sets a model has: the outfits the game dresses it in.
pub fn sets_of(model: Model) -> Vec<u32> {
    looks_of(model).into_iter().map(|l| l.0).collect()
}

/// The same sets, each with the outfit it puts on.
pub fn looks_of(model: Model) -> Vec<(u32, u32)> {
    if !supported() || !catalog::code_is(LIST_OF.0, &LIST_OF.1) {
        return Vec::new();
    }
    // SAFETY: the function's first bytes were checked; it only looks the hash up in a table.
    let f: extern "C" fn(u64) -> usize = unsafe { core::mem::transmute(game_addr(LIST_OF.0)) };
    catalog::set_list(f(model.hash()))
}

/// For tests: the list [`sets_of`] is from, as it is.
#[cfg(feature = "watch")]
pub fn raw_sets_of(model: Model) -> Vec<[u32; 8]> {
    if !catalog::code_is(LIST_OF.0, &LIST_OF.1) {
        return Vec::new();
    }
    // SAFETY: as above.
    let f: extern "C" fn(u64) -> usize = unsafe { core::mem::transmute(game_addr(LIST_OF.0)) };
    catalog::raw_set_list(f(model.hash()))
}

/// Dresses a character in a loaded set of their model.
pub fn dress(who: ScriptHandle, s: Source) -> bool {
    let Some((_, key)) = key_for(s.model, s.set).filter(|_| supported()) else { return false };
    let mut a = Args::new();
    a.handle(who).u64(u64::from(key.0[0]) | u64::from(key.0[1]) << 32).u64(u64::from(key.0[2])).bool(false);
    // SAFETY: (Handle ped, 12-byte request id in two slots, bool) -> bool.
    unsafe { raw::call(&cmd::PED_APPLY_OUTFIT_REQUEST, &a, 1) }.bool()
}

/// The game's record of a model, 0 if it has none.
pub fn archetype_of(model: Model) -> usize {
    if !catalog::code_is(ARCHETYPE.0, &ARCHETYPE.1) {
        return 0;
    }
    let mut id = 0u32;
    // SAFETY: the function's first bytes were checked; it only looks the hash up.
    let f: extern "C" fn(u64, *mut u32, u8) -> usize = unsafe { core::mem::transmute(game_addr(ARCHETYPE.0)) };
    f(model.hash(), &mut id, 0)
}

/// Who wears the pieces of a source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wearer {
    #[default]
    Unknown,
    Man,
    Woman,
    Child,
}

/// The pieces that come with NPCs.
#[derive(Default)]
pub struct Index {
    pub sources: Vec<Source>,
    /// Who wears each source; empty until [`Index::meet`].
    pub wearers: Vec<Wearer>,
    /// Each piece, with the index of its source.
    pub pieces: Vec<(u16, Raw)>,
}

impl Index {
    /// Looks up who the people are that these clothes come with.
    pub fn meet(&mut self) {
        let who = |s: &Source| {
            let at = archetype_of(s.model);
            match catalog::is_female(at) {
                _ if catalog::is_child(at) => Wearer::Child,
                Some(true) => Wearer::Woman,
                Some(false) => Wearer::Man,
                None => Wearer::Unknown,
            }
        };
        self.wearers = self.sources.iter().map(who).collect();
    }

    /// Adds the pieces of another list that aren't in this one.
    fn add(&mut self, more: Index) {
        let at: BTreeMap<(u64, u32), u16> = self.sources.iter().enumerate().map(|(i, s)| ((s.model.hash(), s.set), i as u16)).collect();
        let mut place = Vec::new();
        for s in more.sources {
            place.push(at.get(&(s.model.hash(), s.set)).copied().unwrap_or(self.sources.len() as u16));
            if usize::from(place[place.len() - 1]) == self.sources.len() {
                self.sources.push(s);
            }
        }
        let known: BTreeSet<u32> = self.pieces.iter().map(|p| p.1.hash).collect();
        self.pieces.extend(more.pieces.into_iter().filter(|p| !known.contains(&p.1.hash)).map(|(s, p)| (place[usize::from(s)], p)));
    }
}

/// What VIper's list doesn't have, laid out the same way; `tools/make_more.py` writes it.
const MORE: &[u8] = include_bytes!("more.bin");

/// Reads VIper's index and what it doesn't have. `None` if its data is cut short.
pub fn index() -> Option<Index> {
    let mut all = parse(viper_npc_index::NPC_CACHE)?;
    if let Some(more) = parse(MORE) {
        all.add(more);
    }
    Some(all)
}

/// Little-endian numbers, one after another.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take(&mut self, n: usize) -> Option<u64> {
        let (now, rest) = (self.0.get(..n)?, self.0.get(n..)?);
        self.0 = rest;
        Some(now.iter().rev().fold(0, |v, &x| v << 8 | u64::from(x)))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(self.take(4)? as u32)
    }

    fn list(&mut self, n: u64, width: usize, words: &[u32]) -> Option<Vec<u32>> {
        (0..n).map(|_| words.get(self.take(width)? as usize).copied()).collect()
    }
}

/// The format is in the crate's documentation.
fn parse(data: &[u8]) -> Option<Index> {
    let mut b = Bytes(data.strip_prefix(b"NPC2")?);
    let [sources, kinds, styles, looks, pieces, width] = [b.u32()?, b.u32()?, b.u32()?, b.u32()?, b.u32()?, b.u32()?];
    let mut out = Index::default();
    // Some sets are in there twice.
    let (mut places, mut seen) = (Vec::new(), BTreeMap::new());
    for _ in 0..sources {
        let (model, set) = (b.take(8)?, b.u32()?);
        places.push(*seen.entry((model, set)).or_insert_with(|| {
            out.sources.push(Source { model: Model::from_hash(model), set });
            out.sources.len() as u16 - 1
        }));
    }
    let mut table = |n: u32| (0..n).map(|_| b.u32()).collect::<Option<Vec<u32>>>();
    let (kinds, styles, looks) = (table(kinds)?, table(styles)?, table(looks)?);
    for _ in 0..pieces {
        let hash = b.u32()?;
        let (from, kind, body) = (b.take(2)? as u16, b.take(2)? as usize, b.take(1)? == 1);
        let n = b.take(2)?;
        let variants = b.list(n, width as usize, &styles)?;
        let n = b.take(1)?;
        let look = b.list(n, 2, &looks)?;
        let raw = Raw { hash, name: String::new(), variants, kind: *kinds.get(kind)?, body, look, model: 0, print: 0 }.own_styles();
        let from = places.get(usize::from(from));
        if let Some(from) = from.filter(|_| raw.shows() && !raw.variants.is_empty()) {
            out.pieces.push((*from, raw));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game and the desk in front of it.
    struct Game {
        desk: Desk,
        now: u64,
        /// Every set it was asked for or got back (`false`) with the time; the game's word is the
        /// place of the asking in here.
        log: Vec<(u64, u32, bool)>,
        refuses: bool,
        dead: Vec<u16>,
    }

    fn set(n: u32) -> Source {
        Source { model: Model::from_hash(7), set: n }
    }

    impl Game {
        fn new() -> Game {
            let mut g = Game { desk: Desk::new(), now: 50_000, log: Vec::new(), refuses: false, dead: Vec::new() };
            g.pass(QUIET_MS + 33);
            g
        }

        fn start(&mut self, n: u32) -> Ticket {
            let (log, now, refuses, dead) = (&mut self.log, self.now, self.refuses, &self.dead);
            let t = self.desk.start(now, set(n), |w| !dead.contains(&w));
            self.desk.ask(now, |s| {
                log.push((now, s.set, true));
                (!refuses).then_some(log.len() as u16)
            });
            t
        }

        fn pass(&mut self, ms: u64) {
            for _ in 0..ms.div_ceil(33) {
                self.now += 33;
                let (now, refuses) = (self.now, self.refuses);
                let log = core::cell::RefCell::new(&mut self.log);
                self.desk.turn(
                    now,
                    |s| {
                        log.borrow_mut().push((now, s.set, true));
                        (!refuses).then_some(log.borrow().len() as u16)
                    },
                    |word| {
                        let set = log.borrow()[usize::from(word) - 1].1;
                        log.borrow_mut().push((now, set, false));
                    },
                );
            }
            self.check();
        }

        /// The rules that keep the game going.
        fn check(&self) {
            for (i, a) in self.log.iter().enumerate() {
                let same = self.log.iter().filter(|b| b.0 == a.0);
                assert!(same.clone().all(|b| b.2 == a.2), "asked and given back in one moment: {:?}", self.log);
                assert!(same.count() <= if a.2 { AT_ONCE } else { 1 }, "too many at once: {:?}", self.log);
                let back = self.log[..i].iter().rev().find(|b| b.1 == a.1);
                assert!(!a.2 || back.is_none_or(|b| b.2 || a.0 >= b.0 + APART_MS), "too soon: {:?}", self.log);
            }
        }

        fn got(&self, t: Ticket) -> bool {
            self.desk.order(t).is_some_and(|o| o.got.is_some())
        }

        fn counts(&self) -> (usize, usize) {
            let asked = self.log.iter().filter(|l| l.2).count();
            (asked, self.log.len() - asked)
        }
    }

    #[test]
    fn a_set_is_asked_for_at_once_and_given_back_later() {
        let mut g = Game::new();
        let a = g.start(1);
        assert!(g.got(a) && g.counts() == (1, 0));
        // Somebody else wants it too.
        assert_eq!(g.start(1), a);
        g.desk.stop(a);
        g.pass(100);
        assert!(g.got(a) && g.counts() == (1, 0));
        g.desk.stop(a);
        g.pass(100);
        assert_eq!((g.counts(), g.desk.order(a).is_none()), ((1, 1), true));
        // An old ticket does nothing.
        let b = g.start(1);
        g.desk.stop(a);
        g.desk.end(a);
        g.pass(400);
        assert!(b != a && g.got(b) && g.counts() == (2, 1));
    }

    #[test]
    fn what_is_wanted_again_stays() {
        let mut g = Game::new();
        let a = g.start(1);
        g.desk.stop(a);
        let b = g.start(1);
        g.pass(500);
        assert!(g.got(b) && g.counts() == (1, 0));
        // Not if it is dead: then it is given back and asked for anew.
        g.pass(STALE_MS);
        g.dead.push(1);
        g.desk.stop(b);
        let c = g.start(1);
        assert!(!g.got(c));
        g.pass(500);
        assert!(g.got(c) && g.counts() == (2, 1));
        // The same while somebody holds it.
        g.pass(STALE_MS);
        g.dead.push(3);
        let d = g.start(1);
        assert_ne!(c, d);
        g.pass(500);
        assert!(g.got(d) && g.counts() == (3, 2), "{:?}", g.log);
    }

    #[test]
    fn a_dozen_sets_are_replaced_one_after_another() {
        let mut g = Game::new();
        let first: Vec<Ticket> = (0..12).map(|n| g.start(n)).collect();
        assert_eq!(g.counts().0, AT_ONCE);
        g.pass(100);
        assert_eq!(g.counts(), (12, 0));
        first.iter().for_each(|t| g.desk.end(*t));
        let second: Vec<Ticket> = (0..12).map(|n| g.start(n)).collect();
        assert_eq!(g.counts(), (12, 0));
        g.pass(1_500);
        assert!(second.iter().all(|t| g.got(*t)) && g.counts() == (24, 12), "{:?}", g.log);
        // Everything back, while new ones are wanted all the time.
        second.iter().for_each(|t| g.desk.stop(*t));
        for n in 20..40 {
            g.start(n);
            g.pass(66);
        }
        g.pass(500);
        assert_eq!(g.counts(), (44, 24));
    }

    #[test]
    fn a_refused_set_is_asked_for_a_few_times() {
        let mut g = Game::new();
        g.refuses = true;
        let a = g.start(1);
        g.pass(5_000);
        assert_eq!(g.counts(), (usize::from(TRIES), 0));
        assert_eq!(g.desk.order(a).map(|o| o.refused), Some(TRIES));
        // Whoever wants it next tries again.
        g.refuses = false;
        let b = g.start(1);
        assert!(a != b && g.got(b));
    }

    #[test]
    fn nothing_is_asked_for_right_after_the_mod_starts() {
        let mut g = Game { desk: Desk::new(), now: 50_000, log: Vec::new(), refuses: false, dead: Vec::new() };
        let a = g.start(1);
        g.pass(QUIET_MS);
        assert!(!g.got(a) && g.log.is_empty());
        g.pass(66);
        assert!(g.got(a));
    }

    #[test]
    fn reads_the_index() {
        let i = index().expect("the index can be read");
        assert!(i.sources.len() > 1_600 && i.pieces.len() > 38_000);
        let sets: BTreeSet<(u64, u32)> = i.sources.iter().map(|s| (s.model.hash(), s.set)).collect();
        assert_eq!(sets.len(), i.sources.len(), "each set is there once");
        assert!(i.pieces.iter().all(|(s, r)| usize::from(*s) < i.sources.len() && !r.variants.is_empty()));
    }

    #[test]
    fn cut_data_is_refused() {
        let all = viper_npc_index::NPC_CACHE;
        assert!(parse(&all[..all.len() - 1]).is_none());
        assert!(parse(&all[..30]).is_none());
        assert!(parse(b"NPC1").is_none());
    }
}
