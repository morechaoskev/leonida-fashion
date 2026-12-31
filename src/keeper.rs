//! Keeps the character and the clothes the player chose: after loading, dying, switching between
//! the main characters and starting the game again.
//!
//! A chosen character is kept by telling the game to build the main character with the other model
//! from the start. That can't work for the save that is loaded when the mod starts, because its
//! main character is there already: then the player is turned into the other one once more. A game
//! that doesn't get far after that twice in a row starts without the chosen character.
//!
//! The mod's store holds `character.0` and `character.1` (who Jason and Lucia are), one `look.`
//! line for every character that was dressed, and `starts`.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write;

use viper::appearance::Item;
use viper::{Game, Model, Vec3};

use crate::bed::{self, Now, Rest};
use crate::catalog;
use crate::dress::{self, Answer, Dresser, LEADS};
use crate::fast;
use crate::guise::{self, Fetched, Guise};
use crate::names::capital;
use crate::people::{self, People, NAMES};
use crate::settings::{Keep, Settings};
use crate::wardrobe::{Group, Limit, Wardrobe};

const WHO: [&str; 2] = ["character.0", "character.1"];
const LOOK: &str = "look.";
const STARTS: &str = "starts";
/// Every piece the player had on lately, the newest first.
const RECENT: &str = "recent";
/// The outfits the player saved: `saved.<character>.<number>`.
const SAVED: &str = "saved.";

/// What the player calls them: `named.<character>.<number>`.
const NAMED: &str = "named.";
/// The most letters in such a name.
pub const NAME_MAX: usize = 22;

fn key_of(start: &str, model: Model, n: u32) -> String {
    format!("{start}{:016X}.{n}", model.hash())
}

/// An outfit the player saved for a character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub model: Model,
    pub n: u32,
    /// What the player calls it, if they gave it a name.
    pub name: Option<String>,
    pub items: Vec<Item>,
}

impl Saved {
    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| format!("Outfit {}", self.n))
    }
}

/// The outfits the player saved. Clones share one list: the keeper writes them down, the dresser puts them on.
#[derive(Clone, Default)]
pub struct Outfits(Rc<RefCell<Vec<Saved>>>);

impl Outfits {
    pub fn find(&self, model: Model, n: u32) -> Option<Saved> {
        self.0.borrow().iter().find(|o| (o.model, o.n) == (model, n)).cloned()
    }

    pub fn of(&self, model: Model) -> Vec<Saved> {
        self.0.borrow().iter().filter(|o| o.model == model).cloned().collect()
    }

    fn put(&self, new: Saved) {
        self.remove(new.model, new.n);
        let mut all = self.0.borrow_mut();
        all.push(new);
        all.sort_by_key(|o| o.n);
    }

    fn remove(&self, model: Model, n: u32) {
        self.0.borrow_mut().retain(|o| (o.model, o.n) != (model, n));
    }
}

/// A name as it is kept: one line, no spaces around it, not too long. `None` for nothing.
pub fn name_from(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    let text = text.trim();
    (!text.is_empty()).then(|| capital(text))
}
const MOST_RECENT: usize = 60;

/// Puts what is new in `on` before what was already listed, and lists what was on. Only what the menu
/// has: not the skin, for example.
fn recall(recent: &mut Vec<u32>, before: &[Item], on: &[Item], is_listed: impl Fn(u32) -> bool) {
    let was = |h: u32| before.iter().any(|b| b.hash == h);
    for i in on.iter().rev().filter(|i| is_listed(i.hash) && !crate::wardrobe::is_default_underwear(i.hash)) {
        if !was(i.hash) {
            recent.retain(|h| *h != i.hash);
            recent.insert(0, i.hash);
        } else if !recent.contains(&i.hash) {
            recent.push(i.hash);
        }
    }
    recent.truncate(MOST_RECENT);
}

/// How often [`Keeper::tick`] should be called.
pub const EVERY_MS: u64 = 500;
/// The game needs a moment to finish a new body. An NPC's first clothes are theirs a bit later.
const SETTLE_MS: u64 = 2_500;
const ADOPT_MS: u64 = 5_000;
/// Clothes that stayed on this long after the game made the body are safe.
const SAFE_MS: u64 = 10_000;
/// After this long, the game taking them off again counts as something new.
const CALM_MS: u64 = 60_000;
/// How often the same thing is tried, and how long to wait before the next time.
const TRIES: u8 = 3;
const PAUSE_MS: u64 = 3_000;
/// Clothes the game has only just taken off can come back by themselves.
const LOST_MS: u64 = 1_500;
/// While the player carries something, their clothes are left alone, but not for longer than this: what looks like
/// a load may be there for good.
const LOAD_MS: u64 = 60_000;
/// How many times the break after a refusal gets longer.
const LONGER: u8 = 3;
/// This far from the bed, in meters, clothes that didn't stay on next to it get all the tries again.
const ROOM: f32 = 12.0;
/// Hair that is gone for this long is put back, with a longer break after every time.
const GONE_MS: u64 = 2_000;
const HAIR_TRIES: u8 = 6;
/// The game can keep the hair of a main character off somebody else's face for good.
const LENT_HAIR_TRIES: u8 = 2;
/// The clothes that come along to another character go on this long after that one is there, and wait this long at
/// the most for a body to go on.
const CARRY_MS: u64 = 1_000;
const CARRY_MAX_MS: u64 = 12_000;
/// The game dresses the bodies it makes. One that is still bare after this gets the kept clothes.
const BARE_MS: u64 = 6_000;
/// A story part that needs the main character's own body is over after this long, or once the
/// player could stay the kept character for this long.
const PART_MS: u64 = 600_000;
const STAY_MS: u64 = 30_000;
/// A start is a good one after this long in control; after so many others the character stays off.
const GOOD_MS: u64 = 15_000;
const BAD_STARTS: i64 = 2;
/// How often the game may refuse a kept character at the start.
const REFUSALS: u8 = 20;

/// Looks after one body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Watch {
    /// When the game gave it to the player.
    since: u64,
    /// Since when the clothes have been right.
    right: Option<u64>,
    /// How often they were put back in a row, and from when on they may be again.
    tries: u8,
    next: u64,
    /// Nothing is left to do for this body.
    done: bool,
    /// Whether it was seen to that the body has clothes, whichever.
    covered: bool,
    /// The kept clothes stayed on for a while. What comes and goes from then on is the player's or the
    /// game's doing, and not a body that isn't finished.
    safe: bool,
    /// Since when they have been wrong, and how often in a row the game didn't let them go on.
    wrong: Option<u64>,
    refusals: u8,
    turns: Turns,
}

/// How often the player was turned into the kept character in a row: the story can need the main
/// character's own body, and then it wins. Every turn makes another body, so this outlives them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turns {
    count: u8,
    last: u64,
    /// Since when the player has been the kept character.
    there: Option<u64>,
}

impl Turns {
    /// Whether to turn the player into the kept character now.
    fn again(&mut self, now: u64) -> bool {
        self.there = None;
        if now >= self.last + PART_MS {
            self.count = 0;
        }
        let ok = self.count < TRIES;
        if ok {
            self.count += 1;
            self.last = now;
        }
        ok
    }

    /// The player is who they should be.
    fn fine(&mut self, now: u64) {
        if now.saturating_sub(*self.there.get_or_insert(now)) >= STAY_MS {
            self.count = 0;
        }
    }
}

/// What the player's body is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    /// Who the player has to become.
    missing: Option<Model>,
    /// Whether the clothes are the kept ones; `None` if there are none for this character.
    right: Option<bool>,
}

/// What there is to do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    Become(Model),
    Dress,
    /// The game takes the clothes off every time.
    GiveUp,
    /// Whatever they wear now is what they will wear from now on.
    Adopt,
    /// Their clothes aren't kept, but they need some.
    Cover,
}

impl Watch {
    fn new(now: u64) -> Self {
        Watch { since: now, ..Watch::default() }
    }

    /// The same for another body.
    fn anew(self, now: u64) -> Self {
        Watch { turns: self.turns, ..Watch::new(now) }
    }

    /// The last try had to wait for something else, so it doesn't count.
    fn not_yet(&mut self) {
        self.tries -= 1;
        self.next = 0;
    }

    /// All the tries again, for what is left to look after.
    fn again(&mut self) {
        (self.done, self.tries, self.next, self.right) = (false, 0, 0, None);
    }

    /// The game doesn't take clothes at the moment, like while the player carries a bag of loot. That
    /// was no try, but the next one waits for longer every time.
    fn refused(&mut self, now: u64) {
        self.tries = self.tries.saturating_sub(1);
        self.next = now + (PAUSE_MS << self.refusals);
        self.refusals = (self.refusals + 1).min(LONGER);
    }

    /// The clothes are wrong. What the game only took off goes back on, however long ago it was put on.
    /// If it put others on, those are its own business once it has left the kept ones alone for a while.
    fn wake(&mut self, is_lost: bool, keep: Keep) {
        if is_lost {
            self.done &= self.tries >= TRIES;
        } else if self.safe && keep == Keep::AfterLoading {
            self.done = true;
        }
    }

    /// The player just got something from the wheel, and the game put all their clothes together anew for it. What
    /// it left out won't come back by itself.
    fn hurry(&mut self, now: u64) {
        self.wrong = Some(now.saturating_sub(LOST_MS));
    }

    /// Back from a ride or something else during which nobody looks at the clothes: what is gone now has
    /// nothing to do with what went missing before.
    fn back(&mut self) {
        (self.tries, self.next, self.refusals) = (0, 0, 0);
    }

    fn is_right(&mut self, now: u64) {
        (self.wrong, self.refusals) = (None, 0);
        let long = now.saturating_sub(*self.right.get_or_insert(now));
        self.safe |= long >= SAFE_MS;
        if long >= CALM_MS {
            self.tries = 0;
        }
    }

    fn step(&mut self, now: u64, seen: Seen, keep: Keep) -> Step {
        let age = now.saturating_sub(self.since);
        if age < SETTLE_MS {
            return Step::Nothing;
        }
        match seen.missing {
            Some(who) if self.turns.again(now) => return Step::Become(who),
            Some(_) => {}
            None => self.turns.fine(now),
        }
        if keep == Keep::Off {
            let is_time = age >= BARE_MS && !self.covered;
            self.covered |= is_time;
            return if is_time { Step::Cover } else { Step::Nothing };
        }
        if self.done {
            // What goes missing long after the last time is something new, and gets all the tries.
            if seen.right == Some(true) {
                self.is_right(now);
            } else {
                self.right = None;
            }
            return Step::Nothing;
        }
        match seen.right {
            None if age < ADOPT_MS => Step::Nothing,
            None => Step::Adopt,
            Some(true) => {
                self.is_right(now);
                self.done |= keep == Keep::AfterLoading && self.safe;
                Step::Nothing
            }
            Some(false) => {
                self.right = None;
                let since = *self.wrong.get_or_insert(now);
                if now < self.next || self.safe && now < since + LOST_MS {
                    return Step::Nothing;
                }
                if self.tries == TRIES {
                    self.done = true;
                    return Step::GiveUp;
                }
                // Right after loading, clothes can take a while to show: every break is longer.
                self.next = now + (PAUSE_MS << self.tries);
                self.tries += 1;
                Step::Dress
            }
        }
    }
}

/// Tells what the player got from the game, like a mask from the wheel, from what comes with a body the game makes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Extras {
    /// When this body was first seen with clothes on, and what it had on then of these pieces.
    first: Option<u64>,
    early: Vec<u32>,
    /// What it had on of these pieces the last time.
    last: Vec<u32>,
    /// What each character got later. That stays theirs if they get another body.
    theirs: Vec<(Model, u32)>,
}

impl Extras {
    /// Another body.
    fn anew(&mut self) {
        (self.first, self.early, self.last) = Default::default();
    }

    /// Goes through the pieces of this sort that `who` has on over the kept clothes. `is_safe`: those have been
    /// right for a while. Gives the ones the player got, and whether one of them has only just come, even if it
    /// was there before, like the strap of a gun.
    fn look(&mut self, who: Model, on: &[u32], now: u64, since: u64, is_safe: bool) -> (Vec<u32>, bool) {
        let is_new = now < (since + BARE_MS).max(*self.first.get_or_insert(now) + SETTLE_MS);
        let mut has_come = false;
        let mut all = Vec::new();
        for h in on {
            if !self.theirs.contains(&(who, *h)) {
                if is_new && !self.early.contains(h) {
                    self.early.push(*h);
                }
                if !is_safe && self.early.contains(h) {
                    continue;
                }
                has_come |= !self.early.contains(h);
                self.theirs.push((who, *h));
            } else {
                has_come |= !is_new && !self.last.contains(h);
            }
            all.push(*h);
        }
        self.last = on.to_vec();
        (all, has_come)
    }

    /// The player chose clothes in the wardrobe. All they had on is a part of those now.
    fn forget(&mut self, who: Model) {
        self.theirs.retain(|t| t.0 != who);
    }
}

/// Looks after something of one body the game can lose at any time, however long ago it was dressed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Lost {
    /// Since when it is gone, and since when everything is there.
    gone: Option<u64>,
    fine: Option<u64>,
    tries: u8,
    next: u64,
}

impl Lost {
    /// Whether to do something about it now. Every break is twice as long as the one before, so what
    /// had no room while the game was busy comes back later.
    fn step(&mut self, now: u64, is_gone: bool, tries: u8) -> bool {
        if !is_gone {
            self.gone = None;
            if now.saturating_sub(*self.fine.get_or_insert(now)) >= CALM_MS {
                *self = Lost { fine: self.fine, ..Lost::default() };
            }
            return false;
        }
        self.fine = None;
        let since = *self.gone.get_or_insert(now);
        if now < since + GONE_MS || now < self.next || self.tries >= tries {
            return false;
        }
        self.tries += 1;
        self.next = now + (PAUSE_MS << self.tries);
        true
    }
}

#[derive(Default)]
struct State {
    /// Who the game builds each main character as.
    kept: [Option<Model>; 2],
    /// Who the game didn't take, and how often it was asked.
    refused: [Option<(Model, u8)>; 2],
    /// The clothes each character was given.
    looks: Vec<(Model, Vec<Item>)>,
    recent: Vec<u32>,
    /// The clothes kept by an earlier version are in it too.
    is_recent_whole: bool,
    saved: Outfits,
    watch: Watch,
    /// The hair and beard of this body, and what the game doesn't draw any more.
    hair: Lost,
    unseen: Lost,
    seen: dress::Seen,
    /// What the game last took off and put on by itself, for the log.
    changes: (Vec<u32>, Vec<u32>),
    /// Since when the player has been in control after the start, until that start is a good one.
    trying: Option<u64>,
    started: bool,
    /// A cutscene ran since the clothes were last looked at.
    scene: bool,
    /// They couldn't be looked at for a while, like in a car.
    away: bool,
    /// Since when the player has been carrying something.
    load: Option<u64>,
    extras: Extras,
    /// The game took so much off again and again that the character is left half naked.
    bare: bool,
    rest: Rest,
    /// The bed or the shower they were in last, until they are far from it, and whether the game didn't
    /// let the clothes stay on there.
    bed: Option<Vec3>,
    gave_up: bool,
    /// Something to tell the player once they can read it.
    say: Option<String>,
    /// The face or body from somebody else doesn't stay on this body, so it goes as itself for now, and whether the
    /// player knows about that.
    plain: bool,
    is_told: bool,
}

impl State {
    /// Once it is known what the pieces are.
    fn complete_recent(&mut self, w: &Wardrobe) {
        if self.is_recent_whole || w.is_empty() {
            return;
        }
        self.is_recent_whole = true;
        let is_listed = |h| w.is_listed(h);
        self.recent.retain(|h| is_listed(*h));
        for (_, items) in &self.looks {
            recall(&mut self.recent, items, items, is_listed);
        }
    }

    /// Another body, or the same one built again.
    fn anew(&mut self, now: u64) {
        self.watch = self.watch.anew(now);
        (self.hair, self.unseen, self.seen, self.changes) = Default::default();
        self.extras.anew();
        self.plain = false;
    }

    /// Whether to leave the clothes alone because the player carries something. The game doesn't always take
    /// others then, and puts loot on them like a piece of clothing.
    fn waits_for_load(&mut self, now: u64, carries: bool) -> bool {
        if !carries {
            self.load = None;
            return false;
        }
        now < *self.load.get_or_insert(now) + LOAD_MS
    }
}

/// Clones share one state.
#[derive(Clone, Default)]
pub struct Keeper(Rc<RefCell<State>>);

fn write_look(items: &[Item]) -> String {
    let mut s = String::with_capacity(items.len() * 11);
    for i in items {
        let comma = if s.is_empty() { "" } else { "," };
        let _ = write!(s, "{comma}{:08X}:{}", i.hash, i.variant);
    }
    s
}

fn read_look(text: &str) -> Vec<Item> {
    let item = |part: &str| {
        let (hash, variant) = part.trim().split_once(':')?;
        Some(Item { hash: u32::from_str_radix(hash, 16).ok()?, variant: variant.parse().ok()? })
    };
    text.split(',').filter_map(item).collect()
}

/// Whose something is and its number, by what comes after [`SAVED`] or [`NAMED`]: the store leaves the start that
/// it looked for out.
fn whose(key: &str) -> Option<(Model, u32)> {
    let (model, n) = key.split_once('.')?;
    Some((Model::from_hash(u64::from_str_radix(model, 16).ok()?), n.parse().ok()?))
}

/// The outfits in the store, by what it gives for [`SAVED`] and [`NAMED`].
fn read_saved(looks: &[(String, String)], names: &[(String, String)]) -> Outfits {
    let all = Outfits::default();
    for (key, look) in looks {
        let Some((model, n)) = whose(key) else { continue };
        let name = names.iter().find(|x| whose(&x.0) == Some((model, n))).and_then(|x| name_from(&x.1));
        all.put(Saved { model, n, name, items: read_look(look) });
    }
    all
}

fn hashes(all: &[u32]) -> String {
    match all {
        [] => "nothing".to_string(),
        _ => all.iter().map(|h| format!("{h:08X}")).collect::<Vec<_>>().join(" "),
    }
}

/// What of `want` is not on, and what else is.
fn differences(want: &[Item], on: &[Item]) -> (Vec<u32>, Vec<u32>) {
    let without = |all: &[Item], these: &[Item]| all.iter().map(|i| i.hash).filter(|h| !these.iter().any(|t| t.hash == *h)).collect();
    (without(want, on), without(on, want))
}

/// Whether something wanted is not on, and everything else that is on is only what the game puts on
/// when it takes clothes off: underwear. `guised`: with somebody else's face or body, what this main character is
/// made of is no choice either.
fn only_lost(w: &Wardrobe, on: &[Item], want: &[Item], guised: Option<usize>) -> bool {
    let is_own = |h: u32| guised.is_some_and(|l| w.is_body(h) && (!w.is_listed(h) || guise::is_own(l, h)));
    let is_no_choice = |i: &Item| want.iter().any(|w| w.hash == i.hash) || w.comes_by_itself(i.hash) == Some(false) || is_own(i.hash);
    on.iter().all(is_no_choice) && want.iter().any(|w| !on.iter().any(|i| i.hash == w.hash))
}

/// What the game took off, if it did nothing else.
fn lost_of(w: &Wardrobe, on: &[Item], want: &[Item], guised: Option<usize>) -> Vec<Item> {
    match only_lost(w, on, want, guised) {
        true => want.iter().filter(|w| !on.iter().any(|i| i.hash == w.hash)).copied().collect(),
        false => Vec::new(),
    }
}

/// Whether one of the parts nobody can do without is wanted but not on. `lent`: what is borrowed, with its kinds.
fn is_half(lent: &[(Item, u32)], want: &[Item], on: &[Item]) -> bool {
    let is_there = |all: &[Item], h: u32| all.iter().any(|i| i.hash == h);
    lent.iter().any(|(i, kind)| guise::NEEDED.contains(kind) && is_there(want, i.hash) && !is_there(on, i.hash))
}

/// Another mod that is known to put Jason's and Lucia's own head and body back: Modmee's character editor does that
/// up to three times after every change. It puts the address of its service there for others.
fn rival() -> Option<&'static str> {
    viper_rt::win32::env_var("MODMEE_SERVICE").map(|_| "Modmee")
}

/// What to tell a player who got their own face and body back.
fn undone(other: Option<&str>, name: &str) -> String {
    let other = other.unwrap_or("something else");
    format!("{other} keeps putting {name}'s own face and body back, so {name} looks normal for now. The look comes back after the next loading or ride")
}

/// `want` with what the player got from the game since the clothes went on (`theirs`): a hat from the wheel, a
/// mask, a haircut. It stays on instead of the kept piece it took the place of.
fn after_play(w: &Wardrobe, on: &[Item], mut want: Vec<Item>, theirs: &[u32]) -> Vec<Item> {
    for new in on.iter().filter(|i| theirs.contains(&i.hash)) {
        if want.iter().any(|k| k.hash == new.hash) {
            continue;
        }
        want.retain(|k| on.iter().any(|i| i.hash == k.hash) || !w.swaps(new.hash, k.hash));
        want.push(*new);
    }
    want
}

/// What a character should have on: the kept clothes. A main character's head and the marks on it
/// are the story's: those stay as they are now. A bag of loot is nothing to keep: older versions wrote
/// it down with the clothes.
pub fn wanted(w: &Wardrobe, look: &[Item], now: &[Item], is_lead: bool) -> Vec<Item> {
    let listed = |i: &&Item| w.is_listed(i.hash);
    let mut all: Vec<Item> = look.iter().filter(|i| !is_lead || listed(i)).copied().collect();
    if is_lead {
        all.extend(now.iter().filter(|i| !listed(i)));
    }
    all.retain(|i| !w.is_carried(i.hash));
    all
}

/// Makes the game build a main character with another model from now on, or with their own. The
/// story's scenes need a person: an animal is kept by turning the player into it after loading.
fn build(g: &Game<'_>, lead: usize, who: Option<Model>, before: Option<Model>) -> viper::Result<()> {
    let own = Model::from_hash(LEADS[lead]);
    g.restore_model(own);
    if let Some(old) = before.filter(|b| Some(*b) != who) {
        g.release_model(old);
    }
    let Some(who) = who.filter(|w| !people::is_animal_model(*w)) else { return Ok(()) };
    // It has to be there when the game builds the character.
    g.request_model(who)?;
    g.redirect_model(own, who)
}

impl Keeper {
    /// Reads what was kept when the game was last played. Call it once, when the player is in the
    /// game.
    pub fn start(&self, g: &Game<'_>, settings: &Settings) {
        let store = g.store();
        let hash = |text: &str| u64::from_str_radix(text.trim(), 16).ok().map(Model::from_hash);
        bed::start(g);
        let mut s = self.0.borrow_mut();
        s.started = true;
        s.watch = Watch::new(g.now_ms());
        s.looks = store.with_prefix(LOOK).iter().filter_map(|(k, v)| Some((hash(k)?, read_look(v)))).filter(|l| !l.1.is_empty()).collect();
        // The dresser has the same list, so it is filled, not replaced.
        for outfit in read_saved(&store.with_prefix(SAVED), &store.with_prefix(NAMED)).0.take() {
            s.saved.put(outfit);
        }
        s.recent = store.get(RECENT).map(|v| v.split(',').filter_map(|h| u32::from_str_radix(h.trim(), 16).ok()).collect()).unwrap_or_default();
        if !settings.keep_character {
            return;
        }
        let kept = WHO.map(|key| store.get(key).and_then(|v| hash(&v)).filter(|m| people::may_become(*m) && people::lead_of(*m).is_none()));
        if kept == [None; 2] {
            return;
        }
        let starts = store.get_i64(STARTS).unwrap_or(0);
        if starts >= BAD_STARTS {
            let names: Vec<&str> = kept.iter().flatten().map(|m| people::name_of(*m)).collect();
            viper::log!("{starts} starts ended early; {} not kept any more", names.join(" and "));
            s.say = Some(format!(
                "the game closed early {starts} times, so you are not {} any more. You can choose them again under Characters",
                names.join(" or ")
            ));
            for key in WHO.into_iter().chain([STARTS]) {
                store.remove(key);
            }
            let _ = store.save();
            return;
        }
        let _ = store.set(STARTS, starts + 1);
        let _ = store.save();
        s.trying = Some(0);
        for (lead, who) in kept.into_iter().enumerate() {
            s.refused[lead] = who.map(|w| (w, 0));
        }
        drop(s);
        self.build_kept(g);
    }

    /// Has the game build the main characters as whom they were kept, also if it refuses at first.
    fn build_kept(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        for lead in 0..LEADS.len() {
            let Some((who, times)) = s.refused[lead].take() else { continue };
            match build(g, lead, Some(who), None) {
                Ok(()) => s.kept[lead] = Some(who),
                Err(e) if times < REFUSALS => {
                    viper::log!("can't keep {} as {} yet: {e}", NAMES[lead], people::name_of(who));
                    s.refused[lead] = Some((who, times + 1));
                }
                Err(e) => s.say = Some(format!("the game won't keep you as {}: {}", people::name_of(who), dress::reason(e))),
            }
        }
    }

    /// The outfits the player saved.
    pub fn outfits(&self) -> Outfits {
        self.0.borrow().saved.clone()
    }

    /// Saves an outfit as number `n`, or as a new one. Returns what it is called.
    pub fn save_outfit(&self, g: &Game<'_>, model: Model, n: Option<u32>, items: Vec<Item>) -> viper::Result<String> {
        let all = self.outfits();
        let n = n.unwrap_or_else(|| all.of(model).last().map_or(1, |o| o.n + 1));
        let store = g.store();
        store.set(&key_of(SAVED, model, n), write_look(&items))?;
        store.save()?;
        let new = Saved { model, n, name: all.find(model, n).and_then(|o| o.name), items };
        let title = new.title();
        all.put(new);
        Ok(title)
    }

    /// Gives an outfit another name, or its number again. Returns what it is called now.
    pub fn name_outfit(&self, g: &Game<'_>, model: Model, n: u32, text: &str) -> viper::Result<Option<String>> {
        let all = self.outfits();
        let Some(old) = all.find(model, n) else { return Ok(None) };
        let (store, key, name) = (g.store(), key_of(NAMED, model, n), name_from(text));
        match &name {
            Some(name) => store.set(&key, name)?,
            None => {
                store.remove(&key);
            }
        }
        store.save()?;
        let new = Saved { name, ..old };
        let title = new.title();
        all.put(new);
        Ok(Some(title))
    }

    pub fn delete_outfit(&self, g: &Game<'_>, model: Model, n: u32) -> viper::Result<()> {
        let store = g.store();
        store.remove(&key_of(SAVED, model, n));
        store.remove(&key_of(NAMED, model, n));
        store.save()?;
        self.outfits().remove(model, n);
        Ok(())
    }

    /// The pieces the player had on lately, the newest first.
    pub fn recent(&self) -> Vec<u32> {
        self.0.borrow().recent.clone()
    }

    pub fn kept(&self) -> [Option<Model>; 2] {
        self.0.borrow().kept
    }

    /// The game gave the player another body, or brought them back to life.
    pub fn new_body(&self, g: &Game<'_>) {
        self.0.borrow_mut().anew(g.now_ms());
    }

    /// From now on a main character is `who`, also after loading; `None`: themselves. If the game
    /// doesn't take them now, it is asked again.
    fn keep(&self, g: &Game<'_>, lead: usize, who: Option<Model>) -> viper::Result<()> {
        self.0.borrow_mut().refused[lead] = None;
        let before = core::mem::take(&mut self.0.borrow_mut().kept[lead]);
        let store = g.store();
        store.remove(STARTS);
        store.remove(WHO[lead]);
        let done = build(g, lead, who, before);
        if let Some(who) = who {
            match &done {
                Ok(()) => self.0.borrow_mut().kept[lead] = Some(who),
                Err(e) => {
                    viper::log!("can't keep {} as {} yet: {e}", NAMES[lead], people::name_of(who));
                    self.0.borrow_mut().refused[lead] = Some((who, 1));
                }
            }
            store.set(WHO[lead], format!("{:016X}", who.hash()))?;
            store.save()?;
            return Ok(());
        }
        store.save()?;
        done
    }

    /// The switch on the settings page: starts keeping the present character, or stops keeping any.
    pub fn set_keeping(&self, g: &Game<'_>, on: bool, people: &People) {
        if !on {
            for lead in 0..LEADS.len() {
                if let Err(e) = self.keep(g, lead, None) {
                    viper::log!("can't stop keeping a character: {e}");
                }
            }
            return;
        }
        if let Some(model) = people::model_now(g) {
            self.became(g, model, people);
        }
    }

    fn became(&self, g: &Game<'_>, model: Model, people: &People) {
        let Some(lead) = people.lead(g, self.kept()) else { return };
        // The game can't tell the main characters apart if one is built as the other.
        let who = Some(model).filter(|m| people::lead_of(*m).is_none());
        if self.kept()[lead] == who {
            return;
        }
        if let Err(e) = self.keep(g, lead, who) {
            viper::log!("can't keep {} as {}: {e}", NAMES[lead], people::name_of(model));
            dress::tell(g, "this character will be gone after loading");
        }
    }

    /// Makes the player themselves again, for good.
    pub fn yourself(&self, g: &Game<'_>, people: &People, dresser: &Dresser) -> Answer {
        people::ready(g)?;
        let lead = people.lead(g, self.kept()).ok_or("choose Jason or Lucia from the list below")?;
        self.keep(g, lead, None).map_err(dress::reason)?;
        people.yourself(g, dresser, lead)
    }

    /// Whether anything is kept.
    pub fn is_empty(&self) -> bool {
        let s = self.0.borrow();
        s.looks.is_empty() && s.kept == [None; 2] && s.refused == [None; 2]
    }

    /// How many characters have clothes that are kept.
    pub fn looks(&self) -> usize {
        self.0.borrow().looks.len()
    }

    /// Where they lie or shower, if they are still there.
    #[cfg(feature = "watch")]
    pub fn bed(&self) -> Option<Vec3> {
        self.0.borrow().rest.still_at()
    }

    /// Forgets all characters and clothes. What the player wears now stays on until the game loads.
    pub fn forget(&self, g: &Game<'_>) -> Answer {
        for lead in 0..LEADS.len() {
            self.keep(g, lead, None).map_err(dress::reason)?;
        }
        let store = g.store();
        for (key, _) in store.with_prefix(LOOK) {
            store.remove(&format!("{LOOK}{key}"));
        }
        let mut s = self.0.borrow_mut();
        s.looks.clear();
        s.watch.done = true;
        store.save().map_err(dress::reason)
    }

    /// The wardrobe is open. At their bed or in the shower the kept clothes go on right away: what the
    /// player picks then goes with them, and doesn't take their place.
    pub fn opened(&self, now: u64) {
        let mut s = self.0.borrow_mut();
        if s.rest.get_up() {
            viper::log!("bed: the wardrobe is open, so they get dressed");
            s.scene = false;
            s.anew(now.saturating_sub(SETTLE_MS));
        }
    }

    /// Writes down what the player put on or became, and puts back what the game changed.
    pub fn tick(&self, g: &Game<'_>, settings: &Settings, w: &Wardrobe, people: &People, dresser: &Dresser, guise: &Guise) {
        if !self.0.borrow().started {
            return;
        }
        self.0.borrow_mut().complete_recent(w);
        self.build_kept(g);
        while let Some((model, items)) = dresser.take_news() {
            self.remember(g, model, items, w, &dresser.previous());
        }
        if let Some(model) = people.take_news() {
            let was_kept = self.kept().contains(&Some(model));
            if settings.keep_character {
                self.became(g, model, people);
            }
            let (mut s, now) = (self.0.borrow_mut(), g.now_ms());
            // Whom the player chose themselves gets all the tries.
            s.watch = if was_kept { s.watch.anew(now) } else { Watch::new(now) };
            s.extras.anew();
        }
        // A cutscene builds the character again, hair and all: look after them like after loading.
        if g.cutscene_active() {
            self.0.borrow_mut().scene = true;
        }
        // Ask who the main character is while it can be told.
        let lead = people.lead(g, self.kept());
        dresser.set_lead(lead);
        let (mut lent, own) = people::model_now(g).and_then(people::lead_of).map(|l| guise.parts(l)).unwrap_or_default();
        if self.0.borrow().plain {
            lent.clear();
        }
        dresser.set_lent(lent, own);
        // In bed the game's own clothes are on, whatever goes on over them.
        {
            let mut s = self.0.borrow_mut();
            if s.rest.look(g, lead) == Now::Resting {
                (s.scene, s.bed, s.gave_up) = (true, s.rest.place(), false);
                return;
            }
        }
        if !dress::is_calm(g) {
            self.0.borrow_mut().away = true;
            return;
        }
        let now = g.now_ms();
        {
            let mut s = self.0.borrow_mut();
            if s.waits_for_load(now, dresser.carries(g)) {
                s.away = true;
                return;
            }
            if core::mem::take(&mut s.away) {
                s.watch.back();
                s.plain = false;
                if core::mem::take(&mut s.bare) {
                    dresser.do_with_all();
                }
            }
            if dresser.take_refusal() {
                s.watch.refused(now);
            }
            if core::mem::take(&mut s.scene) {
                s.anew(now);
            }
            let is_far = |bed: Vec3| g.player().and_then(|p| p.position()).is_ok_and(|at| bed.distance(at) >= ROOM);
            if s.bed.is_some_and(is_far) {
                s.bed = None;
                if core::mem::take(&mut s.gave_up) {
                    viper::log!("away from the bed; all the tries again");
                    s.watch.again();
                    dresser.do_with_all();
                }
            }
        }
        self.count_start(g, now);
        if w.is_empty() || dresser.is_busy() || guise.is_busy() || people.coming().is_some() || people.is_looking() {
            return;
        }
        let Some(model) = people::model_now(g) else { return };
        let is_lead = people::lead_of(model).is_some();
        let missing = lead.filter(|_| is_lead).and_then(|l| self.kept()[l]);
        let look = self.0.borrow().looks.iter().find(|l| l.0 == model).map(|l| l.1.clone());
        let on = dresser.worn(g).items;
        // While the game still dresses the player, what they wear says nothing.
        let is_new = now < self.0.borrow().watch.since + BARE_MS;
        if missing.is_none() && !w.is_whole(&on, is_lead) && (is_lead || is_new) {
            return;
        }
        if missing.is_none() && people.carries() {
            self.carry(g, w, people, dresser, model, look.as_deref().unwrap_or(&on));
            return;
        }
        // Somebody else's face or body goes on with the clothes, so it has to be loaded first. It stays
        // on whether the clothes are kept or not.
        let me = lead.filter(|_| is_lead && missing.is_none());
        let plain = self.0.borrow().plain;
        let guised = me.filter(|l| !plain && guise.is_worn(*l));
        let borrows = guised.is_some();
        if borrows && now < self.0.borrow().watch.since + SETTLE_MS {
            return;
        }
        let fetched = guised.map_or(Fetched::Nothing, |l| guise.fetch(g, l));
        if fetched == Fetched::Loading {
            return;
        }
        let keeps = settings.keep_clothes != Keep::Off;
        let (mut keep, mut base) = (settings.keep_clothes, look.as_ref().map(|l| wanted(w, l, &on, is_lead)));
        if let Some(me) = me {
            let changed = match fetched {
                // The hair and the like of it are in the kept clothes, as they are by now.
                Fetched::Ready => Some(guise.over(me, base.as_deref().filter(|_| keeps).unwrap_or(&on), keeps && base.is_some())),
                _ if borrows => None,
                _ if plain => Some(guise.own(me, base.as_deref().filter(|_| keeps).unwrap_or(&on))),
                _ => guise.mended(me, base.as_deref().filter(|_| keeps).unwrap_or(&on)),
            };
            if changed.is_some() {
                base = changed;
                if !keeps {
                    keep = Keep::AfterLoading;
                }
            }
        }
        let mut want = base.map(|items| dresser.possible(g, items, &on));
        let has_come = {
            let mut s = self.0.borrow_mut();
            let (since, is_safe) = (s.watch.since, s.watch.safe);
            let is_kept = |h: u32| want.iter().flatten().any(|i| i.hash == h);
            let others = on.iter().map(|i| i.hash).filter(|h| w.comes_by_itself(*h) == Some(true) && !is_kept(*h));
            let (hair, worn): (Vec<u32>, Vec<u32>) = others.partition(|h| w.is_body(*h));
            let (mut theirs, has_come) = s.extras.look(model, &worn, now, since, is_safe);
            // The game can lose hair and put its own on. A head or half of a body is nobody's haircut: another mod
            // may have put those back, and the skin with them.
            let is_own = |h: u32| guised.is_some_and(|l| guise::is_own(l, h));
            theirs.extend(hair.into_iter().filter(|h| is_safe && w.is_listed(*h) && !is_own(*h)));
            want = want.map(|want| after_play(w, &on, want, &theirs));
            has_come
        };
        let right = want.as_ref().map(|want| fast::same(want, &on));
        // The game sometimes takes a piece off later on, like one of two chains, or everything after a
        // ride. If all it did was take things off, they go back on.
        if right == Some(false) {
            let is_lost = want.as_ref().is_some_and(|want| only_lost(w, &on, want, guised));
            let mut s = self.0.borrow_mut();
            let change = differences(want.as_deref().unwrap_or_default(), &on);
            if s.changes != change {
                viper::log!("other clothes than kept: {} off, {} on", hashes(&change.0), hashes(&change.1));
                s.changes = change;
            }
            s.watch.wake(is_lost, keep);
            if has_come && is_lost {
                s.watch.hurry(now);
            }
        }
        let step = self.0.borrow_mut().watch.step(now, Seen { missing, right }, keep);
        // Once the clothes are fine, or are left as they are.
        let is_settled = right == Some(true) || self.0.borrow().watch.done;
        if let Some(look) = look.filter(|_| step == Step::Nothing && is_settled && missing.is_none() && settings.keep_clothes != Keep::Off) {
            self.find_losses(g, now, &look, dresser, if borrows { LENT_HAIR_TRIES } else { HAIR_TRIES });
        }
        match step {
            Step::Nothing => {}
            Step::Become(who) => {
                viper::log!("the game made {} again; back to {}", people::name_of(model), people::name_of(who));
                if let Err(why) = people.turn_into(g, dresser, who, self.kept(), false) {
                    viper::log!("not now: {why}");
                }
            }
            Step::Dress => {
                let want = want.unwrap_or_default();
                let lost = |h: &u32| w.source_of(*h).is_none() && !catalog::lists(&[*h]);
                let lost: Vec<u32> = want.iter().map(|i| i.hash).filter(lost).collect();
                if !is_lead && !lost.is_empty() && people.look_for(g, model, lost) {
                    viper::log!("looking for the outfit with the head of {}", people::name_of(model));
                    self.0.borrow_mut().watch.not_yet();
                    return;
                }
                let gone = lost_of(w, &on, &want, guised).len();
                viper::log!("putting the kept clothes on; {gone} of {} pieces are gone", want.len());
                if fetched == Fetched::Ready {
                    FACE.run(g, || true);
                }
                let Err(why) = dresser.restore(g, want, "Your clothes") else { return };
                viper::log!("not now: {why}");
                // Better in clothes of their own than in none.
                if !is_lead && !w.is_whole(&on, false) {
                    if let Err(why) = people.own_outfit(g, dresser, 0, false) {
                        viper::log!("no outfit: {why}");
                    }
                }
            }
            Step::GiveUp => {
                // Nobody is somebody else by half: with one of these parts gone, all that is borrowed comes off.
                let parts = guised.map(|l| guise.parts(l).0).unwrap_or_default();
                if let Some(lead) = guised.filter(|_| is_half(&parts, want.as_deref().unwrap_or_default(), &on)) {
                    let other = rival();
                    viper::log!("what {} has from others didn't stay on {TRIES} times ({}); they are themselves for now", NAMES[lead], other.unwrap_or("no known mod"));
                    let mut s = self.0.borrow_mut();
                    s.plain = true;
                    s.watch.again();
                    if !core::mem::replace(&mut s.is_told, true) {
                        dress::tell(g, &undone(other, NAMES[lead]));
                    }
                    return;
                }
                // A piece that never stays on must not be the end for all the others.
                let gone = want.as_deref().map(|want| lost_of(w, &on, want, guised)).unwrap_or_default();
                if !gone.is_empty() {
                    let list = gone.iter().map(|i| format!("{:08X}", i.hash)).collect::<Vec<_>>().join(" ");
                    viper::log!("{list} didn't stay on {TRIES} times; looking after the rest");
                    self.0.borrow_mut().bare |= want.as_ref().is_some_and(|want| w.bares(want, &on));
                    dresser.do_without(g, gone);
                    self.0.borrow_mut().watch.again();
                    return;
                }
                viper::log!("the game changed the clothes {TRIES} times in a row; leaving them");
                let mut s = self.0.borrow_mut();
                s.gave_up = s.bed.is_some();
                if s.gave_up {
                    dress::tell(g, "the game wants the clothes for bed on here, so yours come back when you leave the room");
                } else if settings.keep_clothes == Keep::Always {
                    dress::tell(g, "the game wants other clothes here, so yours come back after the next loading");
                }
            }
            Step::Adopt => {
                self.0.borrow_mut().watch.done = true;
                // The game gives an NPC other clothes every time, and even another face. The main
                // characters' own clothes are the game's business until the player changes them.
                if is_lead || !dress::may_dress(model) {
                    return;
                }
                if !dresser.is_bare(g) {
                    dresser.adopt(g);
                } else if let Err(why) = people.own_outfit(g, dresser, 0, true) {
                    viper::log!("no outfit: {why}");
                }
            }
            Step::Cover => {
                if !is_lead && dress::may_dress(model) && dresser.is_bare(g) {
                    if let Err(why) = people.own_outfit(g, dresser, 0, false) {
                        viper::log!("no outfit: {why}");
                    }
                }
            }
        }
    }

    /// Puts the clothes the player had on before they became this one over `base`, as far as they fit.
    fn carry(&self, g: &Game<'_>, w: &Wardrobe, people: &People, dresser: &Dresser, model: Model, base: &[Item]) {
        let age = g.now_ms().saturating_sub(self.0.borrow().watch.since);
        if age < CARRY_MS {
            return;
        }
        let limit = Limit { female: dress::is_female(g), upto: Group::Npc };
        // Jason and Lucia have usual bodies, and those go on by themselves.
        let halves = match people::lead_of(model) {
            Some(_) => Some(Vec::new()),
            None => guise::halves(model, base),
        };
        let items = w.with_carried(base, &people.carried(), limit, halves.as_deref());
        viper::log!("{} keeps the clothes on (usual body: {}): {}", people::name_of(model), halves.is_some(), write_look(&items));
        match dresser.disguise(g, "Your clothes", items) {
            Err(why) if age < CARRY_MAX_MS => viper::log!("not now: {why}"),
            Err(why) => {
                viper::log!("they don't go on: {why}");
                people.drop_carried();
            }
            Ok(()) => people.drop_carried(),
        }
    }

    /// The game can lose hair or stop showing something at any time, like when a lot of traffic takes
    /// up its memory. Puts that back.
    fn find_losses(&self, g: &Game<'_>, now: u64, look: &[Item], dresser: &Dresser, tries: u8) {
        let mut s = self.0.borrow_mut();
        let s = &mut *s;
        let Some(lost) = dresser.losses(g, look, &mut s.seen) else { return };
        let done = if s.hair.step(now, !lost.hair.is_empty(), tries) {
            let gone: Vec<u32> = lost.hair.iter().map(|i| i.hash).collect();
            viper::log!("hair is gone: {}; putting it back ({})", hashes(&gone), s.hair.tries);
            dresser.restore_hair(g, &lost)
        } else if s.unseen.step(now, !lost.unseen.is_empty(), HAIR_TRIES) {
            viper::log!("not drawn any more: {}; putting it on anew ({})", hashes(&lost.unseen), s.unseen.tries);
            // What is off after that is put back on like anything the game took off.
            s.watch.done = false;
            dresser.drop_unseen(g, &lost)
        } else {
            Ok(())
        };
        if let Err(why) = done {
            viper::log!("not now: {why}");
        }
    }

    fn remember(&self, g: &Game<'_>, model: Model, items: Option<Vec<Item>>, w: &Wardrobe, previous: &[Item]) {
        let store = g.store();
        let key = format!("{LOOK}{:016X}", model.hash());
        let mut s = self.0.borrow_mut();
        let before = s.looks.iter().find(|l| l.0 == model).map_or_else(|| previous.to_vec(), |l| l.1.clone());
        s.looks.retain(|l| l.0 != model);
        s.extras.forget(model);
        s.plain = false;
        match items {
            Some(items) => {
                recall(&mut s.recent, &before, &items, |h| w.is_listed(h));
                let list: Vec<String> = s.recent.iter().map(|h| format!("{h:08X}")).collect();
                let _ = store.set(RECENT, list.join(","));
                let _ = store.set(&key, write_look(&items));
                s.looks.push((model, items));
                // The player's own change is not the game taking something off.
                s.watch.right = None;
            }
            None => {
                store.remove(&key);
                s.watch.done = true;
            }
        }
    }

    /// A start is a good one once the player has been in control for a while.
    fn count_start(&self, g: &Game<'_>, now: u64) {
        let mut s = self.0.borrow_mut();
        if let Some(what) = s.say.take() {
            dress::tell(g, &what);
        }
        match s.trying {
            Some(0) => s.trying = Some(now),
            Some(since) if now >= since + GOOD_MS => {
                s.trying = None;
                let store = g.store();
                store.remove(STARTS);
                let _ = store.save();
            }
            _ => {}
        }
    }
}

/// A part that could close the game is tried with a note in the store. A note that is still there
/// at the next start means that it did.
pub struct Trial(&'static str);

/// The camera that moves the picture on every frame.
pub const SMOOTH_CAMERA: Trial = Trial("trying.smooth_camera");
/// Several pieces of one kind, which the game by itself doesn't have on.
pub const LAYERS: Trial = Trial("trying.layers");
/// The shape of the body.
pub const BODY: Trial = Trial("trying.body");
/// Somebody else's face or body.
pub const FACE: Trial = Trial("trying.face");
/// The lips that open while grills are picked.
pub const MOUTH: Trial = Trial("trying.mouth");
/// The photos beside the names.
pub const PICTURES: Trial = Trial("trying.pictures");
/// After this long the part has shown that it works.
const TRIAL_MS: u64 = 5_000;

impl Trial {
    /// Whether the game closed while this was tried. Forgets it, so that the player can try again.
    pub fn has_failed(&self, g: &Game<'_>) -> bool {
        let store = g.store();
        let failed = store.remove(self.0);
        if failed {
            let _ = store.save();
        }
        failed
    }

    /// Runs `f` with the note in the store.
    pub fn run(&self, g: &Game<'_>, f: impl FnOnce() -> bool) -> bool {
        let store = g.store();
        let _ = store.set(self.0, "1".to_string());
        let _ = store.save();
        let done = f();
        let key = self.0;
        g.after(TRIAL_MS, move |g| {
            let store = g.store();
            store.remove(key);
            store.save()
        });
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::tests::{from_index, with_loot, BAG, CHUTE, TEE};
    use crate::wardrobe::SKIN_TONE;
    use alloc::vec;

    const NOBODY: Seen = Seen { missing: None, right: Some(true) };
    const WRONG: Seen = Seen { missing: None, right: Some(false) };

    fn item(hash: u32, variant: u32) -> Item {
        Item { hash, variant }
    }

    /// Runs a watch for `ms` and collects what it wants done.
    fn run(w: &mut Watch, from: u64, ms: u64, keep: Keep, seen: impl Fn(u64) -> Seen) -> Vec<Step> {
        let times = (0..=ms / EVERY_MS).map(|i| from + i * EVERY_MS);
        times.map(|t| w.step(t, seen(t), keep)).filter(|s| *s != Step::Nothing).collect()
    }

    #[test]
    fn looks_are_read_as_they_were_written() {
        let look = [item(1, 0), item(0xDEAD_BEEF, 7), item(u32::MAX, 12)];
        assert_eq!(write_look(&look), "00000001:0,DEADBEEF:7,FFFFFFFF:12");
        assert!(fast::same(&read_look(&write_look(&look)), &look));
        assert!(read_look("").is_empty());
        assert_eq!(read_look("nonsense,00000001:x,0000000A:2").len(), 1);
    }

    /// Until 0.6.1 none of them was there again after the game had been closed.
    #[test]
    fn a_saved_outfit_is_there_again_after_a_restart() {
        let (who, other) = (Model::from_hash(0xFBF1_DAE4_1545_B75D), Model::from_hash(0x6B13_B6B4_3F95_9856));
        let (a, b) = ([item(3, 0), item(0xDEAD_BEEF, 7)], [item(5, 1)]);
        // What `Store::with_prefix` gives: the keys without what it looked for.
        let kept = |start: &str, model, n, text: &str| (key_of(start, model, n).strip_prefix(start).unwrap().to_string(), text.to_string());
        let looks = [kept(SAVED, who, 12, &write_look(&a)), kept(SAVED, who, 2, &write_look(&b)), kept(SAVED, other, 1, &write_look(&b))];
        let names = [kept(NAMED, who, 12, " Night out "), kept(NAMED, who, 3, "Nobody's"), kept(NAMED, other, 1, "")];
        let all = read_saved(&looks, &names);
        let titles = |model| all.of(model).iter().map(Saved::title).collect::<Vec<_>>();
        assert_eq!((titles(who), titles(other)), (vec!["Outfit 2".to_string(), "Night out".to_string()], vec!["Outfit 1".to_string()]));
        assert!(fast::same(&all.find(who, 12).unwrap().items, &a) && all.find(who, 1).is_none());
        assert!(whose("FBF1DAE41545B75D").is_none() && whose("x.1").is_none());
    }

    #[test]
    fn a_name_is_short_and_one_line() {
        assert_eq!(name_from("  beach\n day "), Some("Beach day".to_string()));
        assert_eq!((name_from(""), name_from("  \t ")), (None, None));
        assert_eq!(name_from(&"x".repeat(60)).unwrap().len(), NAME_MAX);
    }

    #[test]
    fn a_main_character_keeps_the_present_head() {
        let w = from_index();
        let shirt = item(w.pieces.iter().find(|p| !p.body).unwrap().hash, 0);
        // Neither what the mod left out of the menu nor what it doesn't know is the player's choice.
        let (head, wound, older) = (item(w.pieces[w.totals.listed].hash, 0), item(2, 0), item(w.pieces[w.totals.listed + 1].hash, 0));
        assert!(!w.is_listed(head.hash) && !w.is_listed(older.hash) && w.find(2).is_none());
        let now = [head, wound];
        assert!(fast::same(&wanted(w, &[older, shirt], &now, true), &[shirt, head, wound]));
        assert!(fast::same(&wanted(w, &[older, shirt], &now, false), &[older, shirt]));
        // The color of the skin is.
        let [old_tone, tone] = [0, 1].map(|n| item(w.pieces.iter().filter(|p| p.kind == SKIN_TONE).nth(n).unwrap().hash, 0));
        assert!(fast::same(&wanted(w, &[older, shirt, tone], &[head, wound, old_tone], true), &[shirt, tone, head, wound]));
    }

    #[test]
    fn clothes_go_back_on_after_loading() {
        let mut w = Watch::new(1_000);
        assert_eq!(run(&mut w, 1_000, 2_000, Keep::AfterLoading, |_| WRONG), []);
        assert_eq!(w.step(3_500, WRONG, Keep::AfterLoading), Step::Dress);
        assert_eq!(run(&mut w, 4_000, 11_000, Keep::AfterLoading, |_| NOBODY), []);
        assert!(w.done);
        assert_eq!(run(&mut w, 60_000, 60_000, Keep::AfterLoading, |_| WRONG), [], "the game's own wardrobe works");
        assert_eq!(run(&mut Watch::new(0), 0, 30_000, Keep::Off, |_| WRONG), [Step::Cover], "but nobody stays bare");
    }

    #[test]
    fn always_means_always_but_not_against_the_game() {
        let mut w = Watch::new(0);
        assert_eq!(run(&mut w, 0, 100_000, Keep::Always, |_| NOBODY), []);
        assert_eq!(run(&mut w, 100_500, LOST_MS - 500, Keep::Always, |_| WRONG), [], "it can come back by itself");
        assert_eq!(w.step(100_500 + LOST_MS, WRONG, Keep::Always), Step::Dress);
        assert_eq!(run(&mut w, 102_500, 70_000, Keep::Always, |_| NOBODY), []);
        let all = run(&mut w, 173_000, 60_000, Keep::Always, |_| WRONG);
        assert_eq!(all, [Step::Dress, Step::Dress, Step::Dress, Step::GiveUp]);
    }

    #[test]
    fn what_goes_missing_later_gets_all_the_tries_again() {
        let mut w = Watch::new(0);
        let tries: Vec<u64> = (0..60).map(|i| i * EVERY_MS).filter(|t| w.step(*t, WRONG, Keep::AfterLoading) == Step::Dress).collect();
        assert_eq!(tries, [2_500, 5_500, 11_500], "the breaks get longer");
        assert!(w.done && w.tries == TRIES);
        // The last try worked after all.
        assert_eq!(run(&mut w, 40_000, CALM_MS, Keep::AfterLoading, |_| NOBODY), []);
        for round in 1..10 {
            // The game drops one of two chains now and then: `Keeper::tick` wakes the watch up.
            assert!(w.tries < TRIES, "round {round}");
            w.wake(true, Keep::AfterLoading);
            let from = 200_000 * round;
            assert_eq!(run(&mut w, from, LOST_MS, Keep::AfterLoading, |_| WRONG), [Step::Dress]);
            assert_eq!(run(&mut w, from + 2_000, SAFE_MS + CALM_MS, Keep::AfterLoading, |_| NOBODY), []);
            assert!(w.done && w.tries == 0);
        }
    }

    #[test]
    fn every_ride_and_every_mission_can_take_the_clothes_off() {
        let mut w = Watch::new(0);
        assert_eq!(run(&mut w, 0, 20_000, Keep::AfterLoading, |_| NOBODY), []);
        assert!(w.done && w.safe);
        for ride in 1..20 {
            // Much sooner than everything counts as calm again.
            let from = 20_000 * ride;
            w.back();
            w.wake(true, Keep::AfterLoading);
            assert_eq!(run(&mut w, from, 2_000, Keep::AfterLoading, |_| WRONG), [Step::Dress], "ride {ride}");
            assert_eq!(run(&mut w, from + 3_000, 11_000, Keep::AfterLoading, |_| NOBODY), []);
        }
    }

    #[test]
    fn other_clothes_from_the_game_stay_even_if_it_undresses_the_player_first() {
        let mut w = Watch::new(0);
        assert_eq!(run(&mut w, 0, 20_000, Keep::AfterLoading, |_| NOBODY), []);
        w.wake(true, Keep::AfterLoading);
        assert_eq!(w.step(20_500, WRONG, Keep::AfterLoading), Step::Nothing);
        w.wake(false, Keep::AfterLoading);
        assert_eq!(run(&mut w, 21_000, 60_000, Keep::AfterLoading, |_| WRONG), []);
        // But not right after loading, when it does that by itself.
        let mut w = Watch::new(0);
        w.wake(false, Keep::AfterLoading);
        assert_eq!(w.step(3_000, WRONG, Keep::AfterLoading), Step::Dress);
    }

    #[test]
    fn a_refusal_is_no_try() {
        let mut w = Watch::new(0);
        let mut tries = Vec::new();
        for t in (0..240).map(|i| i * EVERY_MS) {
            if w.step(t, WRONG, Keep::AfterLoading) == Step::Dress {
                tries.push(t);
                w.refused(t);
            }
        }
        assert_eq!(tries, [2_500, 5_500, 11_500, 23_500, 47_500, 71_500, 95_500, 119_500]);
        assert!(!w.done);
        assert_eq!(w.step(144_000, WRONG, Keep::AfterLoading), Step::Dress, "it goes on once the bag is gone");
        assert_eq!(run(&mut w, 144_500, 11_000, Keep::AfterLoading, |_| NOBODY), []);
        assert!(w.done && w.refusals == 0);
    }

    #[test]
    fn underwear_from_the_game_goes_and_a_hat_from_the_wheel_stays() {
        use crate::shelves::{Shelf, Slot};
        use crate::wardrobe::{LUCIA_BRA, LUCIA_BRIEFS};
        let w = from_index();
        let first = |is: &dyn Fn(&crate::wardrobe::Piece) -> bool| item(w.pieces[..w.totals.listed].iter().find(|p| is(p)).unwrap().hash, 0);
        let (top, pants) = (first(&|p| p.slot() == Some(Slot::Tee)), first(&|p| p.slot() == Some(Slot::Bottom)));
        let mut hats = w.pieces[..w.totals.listed].iter().filter(|p| p.shelf() == Some(Shelf::Headwear) && p.slot() == Some(Slot::Hat));
        let (cap, other) = (item(hats.next().unwrap().hash, 0), item(hats.last().unwrap().hash, 0));
        let (bra, briefs, glasses) = (item(LUCIA_BRA, 0), item(LUCIA_BRIEFS, 0), first(&|p| p.shelf() == Some(Shelf::Eyewear)));
        let head = item(2, 0);
        let want = [head, top, pants, cap];
        // Everything gone but the game's underwear.
        assert!(only_lost(w, &[head, bra, briefs], &want, None));
        assert_eq!(lost_of(w, &[head, bra, briefs], &want, None).len(), 3);
        // Other clothes are a choice.
        let shirt = item(w.pieces[..w.totals.listed].iter().rfind(|p| p.slot() == Some(Slot::Tee)).unwrap().hash, 0);
        assert!(!only_lost(w, &[head, shirt, pants, cap], &want, None));
        assert!(!only_lost(w, &[head, shirt, pants, cap], &want, Some(0)));
        // A hat and glasses from the wheel: nothing to put right, also if the clothes go missing then.
        let on = [head, top, pants, other, glasses];
        let wheel = [other.hash, glasses.hash];
        let now = after_play(w, &on, want.to_vec(), &wheel);
        assert!(fast::same(&now, &on), "the other cap took the place of the kept one");
        let bare = [head, bra, briefs, other, glasses];
        let now = after_play(w, &bare, want.to_vec(), &wheel);
        assert!(fast::same(&now, &on) && only_lost(w, &bare, &now, None));
        // Without them, or if the game put them on by itself, the kept cap is wanted.
        assert!(fast::same(&after_play(w, &[head, top, pants], want.to_vec(), &wheel), &want));
        assert!(fast::same(&after_play(w, &on, want.to_vec(), &[]), &want));
    }

    /// Kodak Black's face and body on Jason, as they were on December 30, and what Modmee's editor put back.
    #[test]
    fn a_look_another_mod_takes_off_is_put_on_again() {
        let w = from_index();
        let all = |hashes: &[u32]| hashes.iter().map(|h| item(*h, 0)).collect::<Vec<_>>();
        let listed = |n: usize| w.pieces[..w.totals.listed].iter().filter(|p| p.slot() == Some(crate::shelves::Slot::Tee)).nth(n).unwrap().hash;
        let tones = [0x55A0_8B23, 0x025F_155A, 0xBDBF_EF4D, 0x5D08_BCE5, 0x8595_C4C1];
        let kodak = [0x443D_B09C, 0x8473_D44F, 0x8669_B4B1, 0xB54C_5B99, 0xC867_9107];
        let jason = [0x1FFA_54DC, 0x9035_5D25, 0xBF43_D9DD, 0x9BB2_92B4, 0xB9BA_B173, 0x2578_9079];
        let shirt = listed(0);
        let want = all(&[&kodak[..], &tones[..], &[shirt]].concat());
        let own = all(&[&jason[..], &tones[..]].concat());
        // Jason's own parts are nobody's choice, with the shirt gone or still on.
        assert!(only_lost(w, &own, &want, Some(0)));
        assert_eq!(lost_of(w, &own, &want, Some(0)).len(), 6);
        let dressed = [&own[..], &all(&[shirt])].concat();
        assert_eq!(lost_of(w, &dressed, &want, Some(0)), all(&kodak));
        // They are if he borrows nothing, as far as the wardrobe has them, and Lucia's never are his.
        assert!(!only_lost(w, &[&dressed[..], &all(&[listed(1)])].concat(), &want, Some(0)), "another shirt is a choice");
        // By half is nobody: it is told while one of the parts nobody goes without is gone.
        let kinds = [guise::NEEDED[0], guise::NEEDED[1], guise::NEEDED[4]];
        let lent: Vec<(Item, u32)> = all(&kodak[..3]).into_iter().zip(kinds).collect();
        assert!(is_half(&lent, &want, &dressed));
        assert!(!is_half(&lent, &want, &want), "all of it is on");
        assert!(!is_half(&lent, &own, &own), "none of it is wanted");
        assert!(!is_half(&[(item(kodak[0], 0), SKIN_TONE)], &want, &dressed), "a tone is no part");
        assert_eq!(
            undone(Some("Modmee"), "Jason"),
            "Modmee keeps putting Jason's own face and body back, so Jason looks normal for now. The look comes back after the next loading or ride"
        );
        assert!(undone(None, "Lucia").starts_with("something else keeps putting Lucia's own"));
    }

    #[test]
    fn a_gun_on_the_shoulder_costs_no_chains() {
        const STRAP: u32 = 1;
        let jason = Model::from_hash(1);
        let mut e = Extras::default();
        assert_eq!(e.look(jason, &[], 3_500, 1_000, false), (vec![], false));
        // Every time the gun comes to the shoulder, the chains the strap took off are put on at once.
        for round in 0..3 {
            let t = 20_000 + round * 10_000;
            assert_eq!(e.look(jason, &[STRAP], t, 1_000, true), (vec![STRAP], true), "round {round}");
            assert_eq!(e.look(jason, &[STRAP], t + 500, 1_000, true), (vec![STRAP], false), "round {round}");
            assert_eq!(e.look(jason, &[], t + 5_000, 1_000, true), (vec![], false), "round {round}");
        }
    }

    #[test]
    fn a_mask_from_the_wheel_is_told_from_what_comes_with_a_body() {
        const CAP: u32 = 1;
        const MASK: u32 = 2;
        let (jason, lucia) = (Model::from_hash(1), Model::from_hash(2));
        let mut e = Extras::default();
        // The game makes a body at 1 s and has a cap on it; the player puts a mask on a while later. The clothes
        // are never right for long, because the game doesn't take the kept ones.
        assert_eq!(e.look(jason, &[CAP], 3_500, 1_000, false), (vec![], false));
        assert_eq!(e.look(jason, &[CAP], 20_000, 1_000, false), (vec![], false));
        assert_eq!(e.look(jason, &[CAP, MASK], 20_500, 1_000, false), (vec![MASK], true));
        assert_eq!(e.look(jason, &[CAP, MASK], 21_000, 1_000, false), (vec![MASK], false), "it only comes once");
        assert_eq!(e.look(jason, &[CAP], 21_500, 1_000, true), (vec![CAP], false), "it stayed on with the right clothes");
        // The next body comes with the mask, which is still theirs. Another one's is not.
        e.anew();
        assert_eq!(e.look(jason, &[MASK], 33_000, 30_000, false), (vec![MASK], false));
        e.anew();
        assert_eq!(e.look(lucia, &[MASK], 43_000, 40_000, false), (vec![], false));
        // Once they choose clothes in the wardrobe, what they had on is a part of those.
        e.forget(jason);
        e.anew();
        assert_eq!(e.look(jason, &[MASK], 53_000, 50_000, false), (vec![], false));
        // A game that takes long to load dresses the body late.
        e.anew();
        assert_eq!(e.look(jason, &[CAP], 90_000, 60_000, false), (vec![], false));
        assert_eq!(e.look(jason, &[CAP, MASK], 90_000 + SETTLE_MS, 60_000, false), (vec![MASK], true));
    }

    #[test]
    fn a_hat_that_costs_the_player_a_top_brings_it_back_at_once() {
        let mut w = Watch::new(0);
        assert_eq!(run(&mut w, 0, 20_000, Keep::AfterLoading, |_| NOBODY), []);
        w.wake(true, Keep::AfterLoading);
        w.hurry(20_500);
        assert_eq!(w.step(20_500, WRONG, Keep::AfterLoading), Step::Dress);
        assert_eq!(w.step(21_000, WRONG, Keep::AfterLoading), Step::Nothing, "and not twice in a row");
    }

    #[test]
    fn clothes_are_left_alone_while_the_player_carries_a_bag_but_not_for_good() {
        let mut s = State::default();
        assert!(!s.waits_for_load(1_000, false));
        assert!(s.waits_for_load(2_000, true) && s.waits_for_load(50_000, true));
        assert!(!s.waits_for_load(2_000 + LOAD_MS, true), "whatever it is, it stays");
        assert!(!s.waits_for_load(80_000, false) && s.waits_for_load(80_500, true), "another one");
    }

    #[test]
    fn a_bag_of_loot_is_never_kept() {
        let w = with_loot();
        let [shirt, bag, chute] = [TEE, BAG, CHUTE].map(|hash| item(hash, 0));
        for is_lead in [false, true] {
            assert!(fast::same(&wanted(&w, &[shirt, bag], &[shirt, bag, chute], is_lead), &[shirt]), "{is_lead}");
        }
    }

    #[test]
    fn the_kept_character_comes_back_first() {
        let who = Model::from_hash(5);
        let lost = Seen { missing: Some(who), right: Some(false) };
        let mut w = Watch::new(0);
        assert_eq!(w.step(2_000, lost, Keep::AfterLoading), Step::Nothing);
        assert_eq!(w.step(2_500, lost, Keep::AfterLoading), Step::Become(who));
        assert_eq!(w.step(3_000, WRONG, Keep::AfterLoading), Step::Dress);
        let mut w = Watch::new(0);
        let all = run(&mut w, 0, 60_000, Keep::Off, |_| lost);
        assert_eq!(all[..3], [Step::Become(who); 3]);
        assert_eq!(all[3..], [Step::Cover], "not forever");
    }

    #[test]
    fn a_story_part_with_the_own_body_wins() {
        let who = Model::from_hash(5);
        let lost = Seen { missing: Some(who), right: None };
        // The game gives the player their own body back a second after every turn.
        let (mut w, mut t, mut turns) = (Watch::new(0), 0, 0);
        while t < 500_000 {
            t += EVERY_MS;
            if w.step(t, lost, Keep::Off) == Step::Become(who) {
                turns += 1;
                w = w.anew(t);
                w = w.anew(t + 1_000);
            }
        }
        assert_eq!(turns, 3);
        t += PART_MS;
        assert_eq!(w.step(t, lost, Keep::Off), Step::Become(who), "but not forever");
        // Loading now and then is no fight.
        let mut w = Watch::new(0);
        for round in 0..20 {
            let from = round * 100_000;
            assert_eq!(w.step(from + 2_500, lost, Keep::Off), Step::Become(who), "round {round}");
            w = w.anew(from + 3_000);
            assert_eq!(run(&mut w, from + 6_000, 70_000, Keep::Off, |_| NOBODY), [Step::Cover]);
            w = w.anew(from + 100_000);
        }
    }

    #[test]
    fn lost_hair_comes_back_with_longer_and_longer_breaks() {
        let mut l = Lost::default();
        let times: Vec<u64> = (0..1_000).map(|i| i * EVERY_MS).filter(|t| l.step(*t, true, HAIR_TRIES)).collect();
        assert_eq!(times, [2_000, 8_000, 20_000, 44_000, 92_000, 188_000]);
        // Once it has stayed for a while, it can get lost again.
        let from = 600_000;
        assert!((0..=CALM_MS / EVERY_MS).all(|i| !l.step(from + i * EVERY_MS, false, HAIR_TRIES)));
        assert!(!l.step(from + CALM_MS + 500, true, HAIR_TRIES));
        assert!(l.step(from + CALM_MS + 500 + GONE_MS, true, HAIR_TRIES));
        let mut l = Lost::default();
        assert_eq!((0..1_000).filter(|i| l.step(i * EVERY_MS, true, LENT_HAIR_TRIES)).count(), 2);
    }

    #[test]
    fn a_new_npc_keeps_the_first_clothes() {
        let bare = Seen { missing: None, right: None };
        let mut w = Watch::new(0);
        assert_eq!(run(&mut w, 0, 4_500, Keep::AfterLoading, |_| bare), []);
        assert_eq!(w.step(5_000, bare, Keep::AfterLoading), Step::Adopt);
    }
}

#[cfg(test)]
mod recent_tests {
    use super::*;

    #[test]
    fn a_piece_taken_off_stays_listed_and_the_newest_comes_first() {
        let item = |hash| Item { hash, variant: 1 };
        let (mut recent, listed) = (Vec::new(), |h| h != 7);
        recall(&mut recent, &[], &[item(1), item(7)], listed);
        recall(&mut recent, &[item(1)], &[item(1), item(2), item(crate::wardrobe::JASON_BRIEFS)], listed);
        recall(&mut recent, &[item(1), item(2)], &[], listed);
        assert_eq!(recent, [2, 1]);
    }
}
