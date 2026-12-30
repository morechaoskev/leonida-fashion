//! The game's own wardrobe, the one in the safe houses. It saves an outfit only if the character owns
//! every piece of it ("Not all clothes are owned"), and what this mod puts on isn't bought anywhere.
//! So what the player wears can go in there, for good.
//!
//! The wardrobe is a part of the main character's inventory. What is in it is read with the game's own
//! commands. A piece goes in the way a shop books one, which VIper has as
//! [`give_item`](viper::Ped::give_item). The commands, what they answer with, and how fast pieces may
//! follow each other are from Kerosene (<https://github.com/ACDevkit/Kerosene>, MIT; its license is in
//! `designs.txt`), where ReSerendipity found out how the game keeps a piece.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use viper::commands::Args;
use viper::items::Item as Good;
use viper::{Flow, Game, ScriptHandle};

use crate::dress::{self, Answer};
use crate::people;
use crate::shelves::Shelf;
use crate::wardrobe::Wardrobe;

/// (ped) -> the number of an inventory, -1 without one.
const INVENTORY_OF: u64 = 0x5C09_919C_EC2D_CB5D;
/// (inventory, id of what it is in, item, slot, id to fill) -> whether there is one.
const FIND: u64 = 0xE7A3_7576_7792_02C1;
/// (inventory, id, record to fill, false) -> whether there is one.
const RECORD: u64 = 0x3B54_6F76_68FF_1710;
/// (inventory, id, which one, record to fill) -> whether what has this id has so many things in it.
const CHILD: u64 = 0xD4C7_C4BB_3265_B7A0;

/// What the game calls a wardrobe, where it hangs, and the character it belongs to.
const WARDROBE: u32 = 0x350B_CC77;
const WARDROBE_SLOT: u32 = 0x3DAB_BFA7;
const CHARACTER: u32 = 0x4F31_C2D3;
/// The body that is in every wardrobe, Jason's and Lucia's.
const BODIES: [u32; 2] = [0x28B9_713F, 0xF318_83A7];

/// How many things an inventory, a character and a wardrobe have at most, and how deep they are.
const MOST: [u32; 3] = [64, 256, 8_192];
const DEEPEST: usize = 8;

/// One piece at a time and this long apart: faster than that has closed the game.
const APART_MS: u64 = 650;
/// The last one needs a moment until it is there.
const SETTLE_MS: u64 = 1_500;
/// How long the first press counts.
const ASKED_MS: u64 = 10_000;

const ASK: &str = "press Enter again to put {} into the game's wardrobe. They stay in your save for good";
const IN_IT: &str = "these clothes are in the game's wardrobe already";

/// The id of something in an inventory, with the room the game's commands are given for one.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Id([u32; 8]);

/// What the game says about something in an inventory: its id, what it is (+0x10), the id of what it
/// is in (+0x14) and how many things are in it (+0x38).
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Record([u32; 32]);

impl Record {
    const EMPTY: Record = Record([0; 32]);

    fn id_at(&self, word: usize) -> Id {
        let mut id = Id::default();
        id.0[..4].copy_from_slice(&self.0[word..word + 4]);
        id
    }

    fn id(&self) -> Id {
        self.id_at(0)
    }

    fn item(&self) -> u32 {
        self.0[4]
    }

    fn holder(&self) -> Option<Id> {
        Some(self.id_at(5)).filter(|id| *id != Id::default())
    }

    fn count(&self) -> u32 {
        self.0[14]
    }
}

/// An inventory, as the game's commands show it.
trait Inventory {
    fn find(&self, item: u32, slot: u32) -> Option<Id>;
    fn record(&self, id: &Id) -> Option<Record>;
    fn child(&self, id: &Id, i: u32) -> Option<Record>;
}

struct Commands<'a, 'g> {
    g: &'a Game<'g>,
    number: i32,
}

impl<'a, 'g> Commands<'a, 'g> {
    fn of(g: &'a Game<'g>, body: ScriptHandle) -> Option<Self> {
        let mut a = Args::new();
        a.handle(body);
        // SAFETY: the command takes one handle and only reads; the game ignores a handle of nobody.
        let number = unsafe { g.call_by_hash(INVENTORY_OF, &a, 1) }?.i32();
        (number != -1).then_some(Self { g, number })
    }

    fn is_true(&self, command: u64, a: &Args) -> bool {
        // SAFETY: the callers below give each command just what it reads, and buffers of the size
        // it fills, which are there until it is done.
        unsafe { self.g.call_by_hash(command, a, 1) }.is_some_and(|r| r.bool())
    }
}

impl Inventory for Commands<'_, '_> {
    fn find(&self, item: u32, slot: u32) -> Option<Id> {
        let (anywhere, mut id) = (Id::default(), Id::default());
        let mut a = Args::new();
        a.i32(self.number).ptr(&anywhere).u32(item).u32(slot).ptr(&raw mut id);
        self.is_true(FIND, &a).then_some(id)
    }

    fn record(&self, id: &Id) -> Option<Record> {
        let mut out = Record::EMPTY;
        let mut a = Args::new();
        a.i32(self.number).ptr(id).ptr(&raw mut out).bool(false);
        self.is_true(RECORD, &a).then_some(out)
    }

    fn child(&self, id: &Id, i: u32) -> Option<Record> {
        let mut out = Record::EMPTY;
        let mut a = Args::new();
        a.i32(self.number).ptr(id).u32(i).ptr(&raw mut out);
        self.is_true(CHILD, &a).then_some(out)
    }
}

/// What is in the wardrobe of a main character, sorted. Both have theirs in the same inventory.
fn pieces_in(all: &impl Inventory, lead: usize) -> Option<Vec<u32>> {
    let mut top = all.find(WARDROBE, WARDROBE_SLOT)?;
    for _ in 0..DEEPEST {
        let Some(holder) = all.record(&top).and_then(|r| r.holder()) else { break };
        top = holder;
    }
    let inside = |id: Id, count: u32, most: u32| (0..count.min(most)).filter_map(move |i| all.child(&id, i));
    let count = all.record(&top)?.count();
    inside(top, count, MOST[0])
        .filter(|r| r.item() == CHARACTER)
        .flat_map(|who| inside(who.id(), who.count(), MOST[1]))
        .filter(|r| r.item() == WARDROBE)
        .map(|w| inside(w.id(), w.count(), MOST[2]).map(|r| r.item()).collect::<Vec<_>>())
        .find(|pieces| pieces.contains(&BODIES[lead]))
        .map(|mut pieces| {
            pieces.sort_unstable();
            pieces
        })
}

/// What there is to do with what the player wears.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Plan {
    /// These can go in.
    new: Vec<u32>,
    /// So many are in it.
    there: usize,
    /// So many are nothing the game sells or gives: only other people wear them.
    strange: usize,
}

/// `worn` sorted into what is in the wardrobe, what can go in, and what can't. Hair and beards are
/// the barber's, and the skin isn't a piece.
fn plan(worn: &[u32], owned: &[u32], w: &Wardrobe, is_item: impl Fn(u32) -> bool) -> Plan {
    let mut out = Plan::default();
    for &hash in worn {
        let shelf = w.index_of(hash).and_then(|i| w.pieces[i as usize].shelf());
        if shelf.is_none_or(|s| matches!(s, Shelf::Hair | Shelf::Beards)) {
            continue;
        }
        if owned.binary_search(&hash).is_ok() {
            out.there += 1;
        } else if is_item(hash) {
            out.new.push(hash);
        } else {
            out.strange += 1;
        }
    }
    out
}

fn pieces(n: usize) -> String {
    format!("{n} {}", if n == 1 { "piece" } else { "pieces" })
}

/// What to say about the pieces that stay out.
fn strangers(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => ". 1 piece can't: only other people wear it, so the game won't save it".into(),
        _ => format!(". {n} pieces can't: only other people wear them, so the game won't save them"),
    }
}

/// What to say when all of it was tried.
fn result(wanted: usize, there: usize, strange: usize) -> String {
    match there {
        0 => "the game didn't take these clothes into its wardrobe".into(),
        n if n < wanted => format!("{n} of {} went into the game's wardrobe{}", pieces(wanted), strangers(strange)),
        n => format!("{} went into the game's wardrobe{}", pieces(n), strangers(strange)),
    }
}

/// Puts clothes into the game's own wardrobe. Clones share one state.
#[derive(Clone, Default)]
pub struct Closet(Rc<State>);

#[derive(Default)]
struct State {
    /// What the player was asked about, and when.
    asked: RefCell<(u64, Vec<u32>)>,
    /// Pieces are going in.
    is_busy: Cell<bool>,
}

impl Closet {
    /// Whether the player is sure: they pressed Enter on the same clothes a moment ago.
    fn is_sure(&self, new: &[u32], now: u64) -> bool {
        let mut asked = self.0.asked.borrow_mut();
        let is_sure = asked.1 == new && now.saturating_sub(asked.0) < ASKED_MS;
        *asked = if is_sure { (0, Vec::new()) } else { (now, new.to_vec()) };
        is_sure
    }

    /// Asks whether what the player wears should go into the game's wardrobe, and the second time
    /// puts it there.
    pub fn put(&self, g: &Game<'_>, w: &Wardrobe, worn: &[u32]) -> Answer {
        if self.0.is_busy.get() {
            return Err("your clothes are still going into the game's wardrobe; wait a moment".into());
        }
        let lead = lead_now(g).ok_or("only Jason and Lucia have a wardrobe")?;
        let owned = read(g, lead).ok_or("the game's wardrobe can't be read right now")?;
        let p = plan(worn, &owned, w, |hash| g.item_info(Good::from_hash(hash)).is_some_and(|i| !i.is_weapon));
        if p.new.is_empty() {
            let all = match (p.there, p.strange) {
                (0, 0) => return Err("you have no clothes on".into()),
                (0, _) => return Err("these clothes can't go into the game's wardrobe: only other people wear them".into()),
                _ => IN_IT,
            };
            dress::tell(g, &format!("{all}{}", strangers(p.strange)));
            return Ok(());
        }
        if !self.is_sure(&p.new, g.now_ms()) {
            dress::tell(g, &ASK.replace("{}", &pieces(p.new.len())));
            return Ok(());
        }
        viper::log!("the game's wardrobe has {} pieces; {} go in: {:08X?}", owned.len(), p.new.len(), p.new);
        dress::tell(g, &format!("putting {} into the game's wardrobe", pieces(p.new.len())));
        self.start(g, lead, p);
        Ok(())
    }

    fn start(&self, g: &Game<'_>, lead: usize, p: Plan) {
        self.0.is_busy.set(true);
        let (me, mut at, mut next) = (self.clone(), 0, 0);
        g.every(50, move |g| {
            let now = g.now_ms();
            if now < next {
                return Ok(Flow::Continue);
            }
            let is_same = lead_now(g) == Some(lead);
            if let Some(hash) = p.new.get(at).filter(|_| is_same) {
                if let Err(e) = g.player().and_then(|me| me.give_item(Good::from_hash(*hash), 1)) {
                    viper::log!("the game's wardrobe doesn't take {hash:08X}: {e}");
                }
                at += 1;
                next = now + if at < p.new.len() { APART_MS } else { SETTLE_MS };
                return Ok(Flow::Continue);
            }
            me.0.is_busy.set(false);
            if !is_same {
                dress::tell(g, "you are somebody else now, so not all of the clothes went into the game's wardrobe");
                return Ok(Flow::Stop);
            }
            let owned = read(g, lead).unwrap_or_default();
            let (there, missing): (Vec<u32>, Vec<u32>) = p.new.iter().partition(|h| owned.binary_search(h).is_ok());
            viper::log!("the game's wardrobe has {} pieces now; not in it: {missing:08X?}", owned.len());
            dress::tell(g, &result(p.new.len(), there.len(), p.strange));
            Ok(Flow::Stop)
        });
    }
}

/// Which main character the player is, in their own body.
fn lead_now(g: &Game<'_>) -> Option<usize> {
    people::model_now(g).and_then(people::lead_of)
}

fn read(g: &Game<'_>, lead: usize) -> Option<Vec<u32>> {
    pieces_in(&Commands::of(g, people::body_now(g)?)?, lead)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::TEXT_MAX;

    /// Things in things, each by its place in the list: what it is, and what it is in.
    struct Fake(Vec<(u32, Option<usize>)>);

    fn id(i: usize) -> Id {
        Id([i as u32 + 1, 0x8000_0000, 7, 0, 0, 0, 0, 0])
    }

    impl Fake {
        fn inside(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
            self.0.iter().enumerate().filter(move |x| x.1 .1 == Some(i)).map(|x| x.0)
        }

        fn at(&self, i: usize) -> Record {
            let mut r = Record::EMPTY;
            r.0[..4].copy_from_slice(&id(i).0[..4]);
            r.0[4] = self.0[i].0;
            if let Some(holder) = self.0[i].1 {
                r.0[5..9].copy_from_slice(&id(holder).0[..4]);
            }
            r.0[14] = self.inside(i).count() as u32;
            r
        }

        fn place(&self, of: &Id) -> Option<usize> {
            (0..self.0.len()).find(|i| id(*i) == *of)
        }
    }

    impl Inventory for Fake {
        fn find(&self, item: u32, _: u32) -> Option<Id> {
            self.0.iter().position(|x| x.0 == item).map(id)
        }
        fn record(&self, id: &Id) -> Option<Record> {
            self.place(id).map(|i| self.at(i))
        }
        fn child(&self, id: &Id, i: u32) -> Option<Record> {
            let found = self.inside(self.place(id)?).nth(i as usize);
            found.map(|i| self.at(i))
        }
    }

    #[test]
    fn everybody_has_their_own_wardrobe() {
        let mut all = Fake(vec![(1, None), (CHARACTER, Some(0)), (5, Some(0)), (CHARACTER, Some(0)), (WARDROBE, Some(1)), (WARDROBE, Some(3))]);
        all.0.extend([(BODIES[0], Some(4)), (0x30, Some(4)), (0x10, Some(4)), (BODIES[1], Some(5)), (0x20, Some(5))]);
        assert_eq!(pieces_in(&all, 0).unwrap(), [0x10, 0x30, BODIES[0]]);
        assert_eq!(pieces_in(&all, 1).unwrap(), [0x20, BODIES[1]]);
        all.0.truncate(9);
        assert_eq!(pieces_in(&all, 1), None, "hers isn't there");
        assert_eq!(pieces_in(&Fake(vec![(1, None)]), 0), None);
    }

    #[test]
    fn a_record_is_read_the_way_the_game_fills_it() {
        assert_eq!((size_of::<Record>(), align_of::<Record>(), size_of::<Id>()), (128, 16, 32));
        let mut r = Record::EMPTY;
        r.0[0x10 / 4] = 9;
        r.0[0x38 / 4] = 3;
        assert!(r.item() == 9 && r.count() == 3 && r.holder().is_none());
        r.0[0x20 / 4] = 1;
        assert_eq!(r.holder(), Some(Id([0, 0, 0, 1, 0, 0, 0, 0])));
    }

    #[test]
    fn only_what_the_game_knows_goes_in() {
        use crate::wardrobe::tests::{small, CHAIN, HAIR, INK, SHOES, SKIN, TEE};
        let w = small();
        let worn = [HAIR, SKIN, TEE, SHOES, CHAIN, INK, 0xBAD];
        let p = plan(&worn, &[SHOES], &w, |hash| hash != CHAIN);
        assert_eq!(p, Plan { new: vec![TEE, INK], there: 1, strange: 1 }, "no hair, no skin, nothing unknown");
        assert_eq!(plan(&[HAIR, SKIN], &[], &w, |_| true), Plan::default());
    }

    #[test]
    fn it_asks_before_it_changes_the_save() {
        let c = Closet::default();
        assert!(!c.is_sure(&[1, 2], 1_000));
        assert!(c.is_sure(&[1, 2], 1_000 + ASKED_MS - 1));
        assert!(!c.is_sure(&[1, 2], 5_000), "every time");
        assert!(!c.is_sure(&[1, 2], 5_000 + ASKED_MS), "that was too long ago");
        assert!(!c.is_sure(&[1, 3], 6_000 + ASKED_MS), "other clothes");
        assert!(c.is_sure(&[1, 3], 7_000 + ASKED_MS));
    }

    #[test]
    fn it_says_what_happened() {
        assert_eq!(result(5, 5, 0), "5 pieces went into the game's wardrobe");
        assert_eq!(result(1, 1, 0), "1 piece went into the game's wardrobe");
        assert_eq!(result(5, 3, 0), "3 of 5 pieces went into the game's wardrobe");
        assert!(result(5, 0, 2).contains("didn't take"));
        assert!(result(5, 5, 2).ends_with(". 2 pieces can't: only other people wear them, so the game won't save them"));
        assert!(result(2, 2, 1).contains(". 1 piece can't: only"));
        assert!(result(99, 98, 97).chars().count() < TEXT_MAX);
        assert!(IN_IT.len() + strangers(99).len() < TEXT_MAX && ASK.len() + 10 < TEXT_MAX);
    }
}
