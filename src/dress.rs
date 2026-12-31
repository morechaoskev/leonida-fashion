//! Changes the player's clothes: works out the new set of pieces, loads the NPC clothing sets they
//! come with, then has the game stream the clothes in and put them on.
//!
//! A piece can also be tried on: the character shows it, but [`Dresser::worn`] and every later
//! change go by what they really wear. The real clothes stay loaded meanwhile, so that they are back
//! at once. The game can miss a change that comes during another one, so whatever was sent last is
//! looked after until the character wears it.
//!
//! The game leaves some of an outfit out when it puts it together, like the first of two necklaces.
//! What keeps it from having all of it on is lifted for as long as somebody wears them ([`crate::rules`]).
//!
//! The steps and their timing are from KucaMeow's Appearance Menu (GPL-3.0-or-later,
//! https://github.com/viper-mods/mod-appearance-menu).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::appearance::{Item, Outfit};
use viper::{DeathState, Error, Flow, Game, Model, Ped, Player, Result, ScriptHandle};

use crate::bed;
use crate::bones;
use crate::catalog;
use crate::fast::{self, Ready};
use crate::guise;
use crate::keeper::{self, Outfits};
use crate::layers::Mode;
use crate::names::capital;
use crate::notice;
use crate::npcs::NPCS;
use crate::palettes;
use crate::rules::{self, Rules};
use crate::sets::{self, Ticket};
use crate::shelves::{Shelf, Slot};
use crate::wardrobe::{is_default_underwear, Change, Group, Piece, Wardrobe};

/// The main characters; anyone else has to pass [`catalog::is_adult`].
pub const LEADS: [u64; 2] = [0xFBF1_DAE4_1545_B75D, 0x6B13_B6B4_3F95_9856];

/// How long an NPC clothing set may take to load.
const SET_LOAD_MS: u64 = 12_000;
/// How long the clothes themselves may take to stream in.
const STREAM_MS: u64 = 10_000;
/// How long the character takes to change.
const SHOW_MS: u64 = 500;
/// Clothes that are still on after this long stay on.
const SURE_MS: u64 = 2_000;
/// How often it is looked how far the clothes are: while something is missing, and after that.
const STEP_MS: u64 = 50;
const REST_MS: u64 = 500;
/// How long the game's rules stay lifted at least: it may put the clothes together in the background.
const LIFTED_MS: u64 = 1_500;
/// How often it is looked whether somebody still has on together what the rules keep apart.
const RULES_MS: u64 = 1_000;
/// How often clothes that got lost are sent again, and how often the real ones are asked for.
const TRIES: u8 = 5;
/// The game can be too busy to take clothes: then they are offered again this often, for so long.
const OFFER_MS: u64 = 250;
const OFFERS_MS: u64 = 3_000;
/// The game makes a look of up to [`catalog::QUEUE_MOST`] outfits, and lets go of the older ones once a new one is
/// there. With so many waiting, another one would only be in the way.
const CROWD: usize = catalog::QUEUE_MOST - 8;
/// So many outfits before the last one are kept in mind.
const EARLIER: usize = 8;
/// How long the game may take to draw all of it. Something to look at goes sooner: until then the
/// character may be bare.
const DRAW_MS: u64 = 3_000;
const TRIAL_DRAW_MS: u64 = 2_000;
/// When it is too early to tell, it is looked at again this often.
const LOOK_MS: u64 = 500;
/// The game uses an outfit a little longer than it takes to change into it.
const FREE_MS: u64 = 2_000;
/// Sets that stay loaded although nothing of them is worn: the player may come back to them.
const SPARE_SETS: usize = 24;
/// How long the game gets for a piece it left out of an outfit that it was given twice.
const LEFT_OUT_MS: u64 = 3_000;
/// If the bones of an outfit can't be counted, nothing is added from here on: one piece brings up to
/// 150.
const MOST_BONES: i32 = bones::MOST as i32 - 149;
/// After so many pieces in a row that were not drawn, it is the check that is wrong.
const DOUBTS: u8 = 4;

const UNSEEN: &str = "it doesn't show on your character";
const CHANGING: &str = "the game is changing your clothes; try again in a moment";
const REFUSED: &str = "the game won't change your clothes right now; try again in a moment";
const HANDS_FULL: &str = "the game won't change your clothes while you carry something; put it down and try again";
const STUCK: &str = "the game is stuck with your clothes; loading your save makes it work again";
const TOO_MUCH: &str = "your character wears about as much as the game can handle; take something off first";

/// What didn't work, for the player to read: without a capital letter and a full stop.
pub type Answer<T = ()> = core::result::Result<T, String>;

/// A piece in one of its styles, or a ready-made outfit (an index in the wardrobe's list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Piece(Item),
    Outfit(u32),
    /// All the tattoos somebody has on at once: who, and in which of their looks.
    Ink(u16, u16),
    /// An outfit the player saved for this character, by its number.
    Saved(u32, Part),
}

/// How much of a saved outfit goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    /// Not the hair, the makeup and the tattoos.
    Clothes,
}

/// How far trying something on is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Loading,
    On,
    /// It can't be shown, and why.
    Misfit(String),
}

/// What a change is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum For {
    /// The player wants it.
    Good,
    /// The player wants the character's own clothes back.
    Own,
    /// The clothes the mod has written down come back after loading.
    Kept,
    /// Only for looking at it.
    Trial,
}

/// A change of clothes.
#[derive(Clone)]
struct Job {
    id: u64,
    who: ScriptHandle,
    model: Model,
    /// What the character has on before it.
    old: Vec<Item>,
    /// What they really wear before it: the same, unless something is being tried on.
    real: Vec<Item>,
    items: Vec<Item>,
    /// What it is about, for the log.
    what: String,
    is_for: For,
}

impl Job {
    /// Whether there is something else to go back to.
    fn can_go_back(&self) -> bool {
        self.is_for != For::Kept && !fast::same(&self.items, &self.real)
    }
}

/// Something the player looks at on their character without wearing it.
struct Trial {
    who: ScriptHandle,
    /// What they really wear, and the same loaded for the way back.
    real: Vec<Item>,
    home: Outfit,
    /// How often the way back was asked for.
    asked: u8,
    /// What was put on them last.
    on: Vec<Item>,
    what: Pick,
    phase: Phase,
    /// The player is done looking. It ends once the real clothes are back.
    over: bool,
}

/// The clothes sent to the game last, until the character wears them.
struct Sent {
    id: u64,
    who: ScriptHandle,
    items: Vec<Item>,
    outfit: Outfit,
    /// The change it is for; `None` for the way back to the real clothes.
    job: Option<Job>,
    /// The outfit is not needed for anything else.
    is_spare: bool,
    at: u64,
    tries: u8,
    /// What the character had on since they were last seen in what was sent.
    earlier: Vec<Vec<Item>>,
    /// The pieces the game by itself has only one of, two by two.
    rivals: Vec<(Item, Item)>,
    /// The game left something out, so it got them once more.
    was_short: bool,
    /// The same for parts of a body.
    was_bare: bool,
    /// All of them have been on.
    was_on: bool,
    /// What was on at the last look, and when the next one is.
    on: Vec<Item>,
    look_at: u64,
}

impl Sent {
    /// Puts them on once more.
    fn again(&mut self, now: u64) -> bool {
        if self.tries == 0 {
            return false;
        }
        self.tries -= 1;
        self.at = now;
        fast::apply(self.outfit, self.who)
    }

    /// Writes to the log what is on together against the game's rules, and whether it is drawn.
    fn log_rivals(&self, drawn: &[u32]) {
        for (a, b) in &self.rivals {
            let how = |i: &Item| if drawn.contains(&i.hash) { "drawn" } else { "not drawn" };
            viper::log!(
                "on together: {:08X} style {:08X} ({}) and {:08X} style {:08X} ({})",
                a.hash,
                a.variant,
                how(a),
                b.hash,
                b.variant,
                how(b)
            );
        }
    }
}

/// What became of the clothes that were sent.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// All of them are on.
    On,
    /// What is on is still from before: an earlier outfit, or one with a piece that should be gone.
    Behind,
    /// The game left these out, each because of another one that is on.
    LeftOut(Vec<(Item, Item)>),
    /// Something else is missing, which is the game's own doing.
    Other,
}

/// A loaded set.
struct Hold {
    ticket: Ticket,
    /// Higher for the ones used later.
    used: u64,
}

#[derive(Default)]
struct State {
    wardrobe: Rc<Wardrobe>,
    outfits: Outfits,
    /// Goes up with every change, so that a later one stops an earlier one.
    job: u64,
    /// The last change that is not only for looking at it.
    wish: u64,
    /// A change on its way.
    busy: Option<Job>,
    sent: Option<Sent>,
    /// How many times something was sent.
    sends: u64,
    trial: Option<Trial>,
    /// What each character wore before the first change.
    before: Vec<(Model, Vec<Item>)>,
    /// What the player wore before the last change.
    previous: Vec<Item>,
    /// What the mod put on everyone it dressed: the other main character may still wear it.
    dressed: Vec<(ScriptHandle, Vec<Item>)>,
    /// The last change until someone asks for it; no clothes: the character's own are back.
    news: Option<(Model, Option<Vec<Item>>)>,
    holds: BTreeMap<u16, Hold>,
    uses: u64,
    /// Pieces in a row that were not drawn.
    doubts: u8,
    /// The game refused to put the kept clothes on.
    refused: bool,
    /// Kept pieces the game didn't take for this character, though it has them.
    lacks: (Option<ScriptHandle>, Vec<Item>),
    /// What the main character has from somebody else that is no choice of the wardrobe, like the two halves of
    /// a body, each with its kind. It goes along with every change of clothes.
    lent: Vec<(Item, u32)>,
    /// What nobody can do without: the main character's own head and halves of a body, each with its kind.
    own: Vec<(Item, u32)>,
    /// Whether the game's rules are where the mod expects them, whether the player wants more on than
    /// they allow, and whether that was so since the game started.
    knows_rules: bool,
    adds: bool,
    has_added: bool,
    rules: Rules,
    /// Until when they stay lifted at least.
    lifted_until: u64,
    /// When to look next whether what stays lifted is still needed.
    rules_at: u64,
    /// Two pieces that don't stay on together even so, the lower hash first.
    apart: BTreeSet<(u32, u32)>,
    /// The bones of an outfit can be counted.
    counts: bool,
    /// Which main character the player is, whatever they look like.
    lead: Option<usize>,
}

/// What the player wears, as the menu shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worn {
    pub items: Vec<Item>,
    /// Pieces that are still loading.
    pub loading: Vec<Item>,
}

/// Changes the player's clothes. Clones share one state.
#[derive(Clone, Default)]
pub struct Dresser(Rc<RefCell<State>>);

/// Whether the mod may dress this model: a main character or surely a grown person.
pub fn may_dress(model: Model) -> bool {
    LEADS.contains(&model.hash()) || catalog::is_adult(sets::archetype_of(model))
}

/// Whether the player's body is a main character's.
fn is_lead(g: &Game<'_>) -> bool {
    g.player().and_then(|p| p.model()).is_ok_and(|m| LEADS.contains(&m.hash()))
}

/// Whether the model is Lucia's; `None` if it is neither hers nor Jason's.
pub fn female_lead(model: Model) -> Option<bool> {
    LEADS.iter().position(|l| *l == model.hash()).map(|i| i == 1)
}

/// The player's handle and model, if the mod may dress them.
fn subject(g: &Game<'_>) -> Result<(ScriptHandle, Model)> {
    let me = g.player()?;
    let (who, model) = (me.entity().handle()?, me.model()?);
    if may_dress(model) {
        return Ok((who, model));
    }
    Err(Error::Refused("the wardrobe only fits grown-up people"))
}

/// Whether the player is a woman; `None` if that can't be told.
pub fn is_female(g: &Game<'_>) -> Option<bool> {
    let model = g.player().ok()?.model().ok()?;
    match LEADS.iter().position(|l| *l == model.hash()) {
        Some(i) => Some(i == 1),
        None => catalog::is_female(sets::archetype_of(model)),
    }
}

/// Whether the character just stands around, so that something can be tried on.
pub fn is_calm(g: &Game<'_>) -> bool {
    let stands =
        |p: &Player<'_>| matches!(p.vehicle(), Ok(None)) && matches!(p.death_state(), Ok(DeathState::Alive | DeathState::Other(_)));
    !g.cutscene_active() && g.player().is_ok_and(|p| stands(&p))
}

/// What an error means to the player.
pub fn reason(e: Error) -> String {
    match e {
        // What VIper only gives a name to; the rest are sentences.
        Error::Refused("the player switch" | "ped creation" | "model request") => {
            "the game didn't allow it just now; try again in a moment".to_string()
        }
        Error::Refused(why) => why.to_string(),
        Error::EntityGone => "your character changed; try again".to_string(),
        e => e.to_string(),
    }
}

/// A reason as a sentence of its own.
pub fn sentence(why: &str) -> String {
    let mut s = capital(why);
    if !s.ends_with('.') {
        s.push('.');
    }
    s
}

/// Tells the player what didn't work.
pub fn tell(g: &Game<'_>, why: &str) {
    if notice::put(&sentence(why), g.now_ms()) {
        viper::log!("said: {why}");
        return;
    }
    if let Err(e) = g.notify(&format!("Leonida Fashion: {why}.")) {
        viper::log!("can't show a message ({e}): {why}");
    }
}

/// For tests: pieces are asked for in just the style they are given in.
#[cfg(feature = "watch")]
pub static AS_ASKED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// `items` with every piece in a style it has, as far as the game has it loaded: it takes a piece in a
/// style that another one has, but never shows it. What is in `on` is fine as it is.
fn in_their_styles(items: Vec<Item>, on: &[Item]) -> Vec<Item> {
    #[cfg(feature = "watch")]
    if AS_ASKED.load(core::sync::atomic::Ordering::Relaxed) {
        return items;
    }
    let held = |i: Item| if on.contains(&i) { i } else { Item { variant: catalog::held_style(i.hash, i.variant), ..i } };
    items.into_iter().map(held).collect()
}

/// `items` with the parts of a body in the styles they are on in: the game may pick those by itself. `is_choice`
/// tells which pieces the player can choose in the menu.
fn as_they_are(items: Vec<Item>, on: &[Item], is_choice: impl Fn(u32) -> bool) -> Vec<Item> {
    let now = |i: Item| on.iter().find(|o| o.hash == i.hash).filter(|_| !on.contains(&i) && !is_choice(i.hash)).copied().unwrap_or(i);
    items.into_iter().map(now).collect()
}

/// Whether the game still has so many outfits of somebody to put together that another one has to wait.
fn is_crowded(p: &Ped<'_>) -> bool {
    fast::queue(p).is_some_and(|q| q.len() >= CROWD)
}

/// The clothes the character would look bare without, if the game didn't draw them.
pub fn must_show(w: &Wardrobe, hash: u32) -> bool {
    if is_default_underwear(hash) {
        return false;
    }
    let slot = w.find(hash).filter(|p| !p.body).and_then(|p| p.slot());
    slot.is_some_and(|s| s.layer().is_some() || s.is_whole_body() || s == Slot::Feet)
}

/// Writes to the log whenever the game puts something on the player or takes it off, drawn or not.
#[cfg(feature = "watch")]
pub fn watch(g: &Game<'_>, dresser: &Dresser) {
    let (me, mut last) = (dresser.clone(), (Vec::new(), Vec::new()));
    g.every(250, move |g| {
        let Ok(now) = g.player().map(|p| fast::seen(&p)) else { return Ok(Flow::Continue) };
        if now == last {
            return Ok(Flow::Continue);
        }
        let s = me.0.borrow();
        let names = |a: &[u32], b: &[u32]| {
            let name = |h: &u32| s.wardrobe.find(*h).map_or("?", |p| p.page()).to_string();
            let mut b = b.to_vec();
            // One that is in the list twice counts twice.
            let left = a.iter().filter(|h| b.iter().position(|x| x == *h).map(|i| b.swap_remove(i)).is_none());
            left.map(|h| format!("{h:08X} {}", name(h))).collect::<Vec<_>>().join(", ")
        };
        let (on, off) = (names(&now.0, &last.0), names(&last.0, &now.0));
        let (seen, gone) = (names(&now.1, &last.1), names(&last.1, &now.1));
        viper::log!(
            "WATCH {} on, {} drawn, lifted: {}; on [{on}] off [{off}] drawn [{seen}] not drawn any more [{gone}]",
            now.0.len(),
            now.1.len(),
            s.rules.is_lifted()
        );
        last = now;
        Ok(Flow::Continue)
    });
}

impl Dresser {
    pub fn set_wardrobe(&self, w: Rc<Wardrobe>) {
        self.0.borrow_mut().wardrobe = w;
    }

    /// Where the outfits are that the player saves.
    pub fn set_outfits(&self, all: Outfits) {
        self.0.borrow_mut().outfits = all;
    }

    /// Whether more may be on than the game's rules allow, like several necklaces, if this version of
    /// the game lets the mod do it.
    pub fn set_adding(&self, on: bool) {
        let mut s = self.0.borrow_mut();
        s.knows_rules = rules::supported();
        s.adds = on && s.knows_rules && fast::sees_all();
    }

    /// Which main character the player is.
    pub fn set_lead(&self, lead: Option<usize>) {
        self.0.borrow_mut().lead = lead;
    }

    /// What the main character has from somebody else, and what of their own takes its place where that doesn't
    /// go on, each piece with its kind.
    pub fn set_lent(&self, parts: Vec<(Item, u32)>, own: Vec<(Item, u32)>) {
        let mut s = self.0.borrow_mut();
        (s.lent, s.own) = (parts, own);
    }

    /// Whether the game can have several pieces of one kind on.
    pub fn is_adding(&self) -> bool {
        self.0.borrow().adds
    }

    /// Goes up when more is known about what doesn't stay on together.
    pub fn lessons(&self) -> usize {
        self.0.borrow().apart.len()
    }

    /// What the player wears now, counting a change on its way but not what is being tried on.
    pub fn worn(&self, g: &Game<'_>) -> Worn {
        let s = self.0.borrow();
        let Ok((who, items)) = s.current(g) else { return Worn::default() };
        let loading: Vec<Item> = match s.busy.as_ref().filter(|j| j.who == who && j.is_for != For::Trial) {
            Some(j) => j.items.iter().filter(|i| !j.real.contains(i)).copied().collect(),
            None => Vec::new(),
        };
        Worn { items, loading }
    }

    /// Puts a piece or an outfit on. What is being tried on just stays on.
    pub fn wear(&self, g: &Game<'_>, pick: Pick, mode: Mode) -> Answer {
        let female = is_female(g);
        self.change(g, For::Good, |s, worn, model| s.plan(worn, pick, mode, model, female))
    }

    /// Takes pieces off.
    pub fn take_off(&self, g: &Game<'_>, hashes: &[u32]) -> Answer {
        self.change(g, For::Good, |s, worn, model| {
            let items = match female_lead(model) {
                // Their underwear stays, so everything else may come off.
                Some(female) => {
                    let rest = worn.iter().copied().filter(|i| !hashes.contains(&i.hash)).collect();
                    Some(s.wardrobe.with_underwear(rest, female)).filter(|i| !i.is_empty())
                }
                None => s.wardrobe.without(worn, hashes),
            };
            let items = items.ok_or("one piece of clothing has to stay on")?;
            Ok((items, "Taking it off".to_string()))
        })
    }

    /// Dresses a main character in all of these, with another face or body among them.
    pub fn disguise(&self, g: &Game<'_>, what: &str, items: Vec<Item>) -> Answer {
        // What they had from others until now is in there, as far as it stays.
        self.0.borrow_mut().lent.clear();
        self.change(g, For::Good, |s, _, _| match s.wardrobe.is_whole(&items, is_lead(g)) {
            true => Ok((items, what.to_string())),
            false => Err("there is not enough of a person in this look".to_string()),
        })
    }

    /// Changes into exactly these pieces again. If not all of them can be had, that is no news.
    pub fn restore(&self, g: &Game<'_>, items: Vec<Item>, what: &str) -> Answer {
        self.change(g, For::Kept, |s, _, _| match s.wardrobe.is_whole(&items, is_lead(g)) {
            true => Ok((items, what.to_string())),
            false => Err("there is not enough of a person in these clothes".to_string()),
        })
    }

    /// What of the kept clothes the game can put on the player, who has these `on`.
    pub fn possible(&self, g: &Game<'_>, items: Vec<Item>, on: &[Item]) -> Vec<Item> {
        let s = self.0.borrow();
        let mut items = in_their_styles(as_they_are(items, on, |h| s.wardrobe.is_listed(h)), on);
        let (me, model) = subject(g).ok().unzip();
        if me.is_some() && s.lacks.0 == me {
            items.retain(|i| !s.lacks.1.contains(i));
        }
        // What the game doesn't have now can't go on, but must not keep the rest from being right. It
        // is wanted again as soon as the game has it.
        items.retain(|i| on.iter().any(|o| o.hash == i.hash) || !s.is_away(i.hash));
        if !s.adds {
            // Of several of one kind, the last one is all that stays on.
            items = s.wardrobe.one_of_each(&items);
        }
        let Some(female) = model.and_then(female_lead) else { return items };
        // Like in every change, or clothes that were kept with underwear below them would never be right.
        let mut items = s.wardrobe.with_underwear(s.with_body(items, me), female);
        // What the clothes cover is not lost.
        let is_on = |i: &Item| on.iter().any(|o| o.hash == i.hash);
        if items.iter().any(|i| !is_on(i) && !s.wardrobe.is_listed(i.hash)) {
            let covered = s.covered(&items);
            items.retain(|i| is_on(i) || !covered.contains(i));
        }
        items
    }

    /// Pieces that don't stay on this body, whatever is tried. The rest is looked after without them.
    pub fn do_without(&self, g: &Game<'_>, items: Vec<Item>) {
        if let Ok((who, _)) = subject(g) {
            self.0.borrow_mut().lack(who, items.into_iter());
        }
    }

    /// Which of these pieces are not on for a reason: this body does without them, or the clothes cover them.
    pub fn absent(&self, g: &Game<'_>, items: &[Item]) -> (Vec<u32>, Vec<u32>) {
        let s = self.0.borrow();
        let who = subject(g).ok().map(|c| c.0);
        let is_out = |i: &&Item| who.is_some() && s.lacks.0 == who && s.lacks.1.iter().any(|l| l.hash == i.hash);
        let on = s.current(g).map(|c| c.1).unwrap_or_default();
        let all: Vec<Item> = on.iter().chain(items.iter().filter(|i| !on.iter().any(|o| o.hash == i.hash))).copied().collect();
        (items.iter().filter(is_out).map(|i| i.hash).collect(), s.covered(&all).iter().map(|i| i.hash).collect())
    }

    /// Whether the player carries something: loot on the back, or anything in their hands but a gun. One on the
    /// shoulder hangs on a strap that is a piece of clothing.
    pub fn carries(&self, g: &Game<'_>) -> bool {
        let Ok(me) = g.player() else { return false };
        let has = |is: &dyn Fn(&Wardrobe, u32) -> bool| !fast::having(&me, |h| is(&self.0.borrow().wardrobe, h)).is_empty();
        let has_gun = || me.is_armed().unwrap_or(false) || has(&Wardrobe::is_gun_strap);
        has(&Wardrobe::is_carried) || me.entity().handle().is_ok_and(|who| fast::carries(g, who)) && !has_gun()
    }

    /// Whether the game refused to put the kept clothes on since the last call.
    pub fn take_refusal(&self) -> bool {
        core::mem::take(&mut self.0.borrow_mut().refused)
    }

    /// Looks after those too again.
    pub fn do_with_all(&self) {
        self.0.borrow_mut().lacks = Default::default();
    }

    /// What was worn before the last change.
    pub fn previous(&self) -> Vec<Item> {
        self.0.borrow().previous.clone()
    }

    /// What of the kept clothes the character has lost, whatever was sent. `seen` is what the game has
    /// drawn so far while the same things were on. `None` if it can't be told right now.
    pub fn losses(&self, g: &Game<'_>, look: &[Item], seen: &mut Seen) -> Option<Losses> {
        let s = self.0.borrow();
        if s.busy.is_some() || s.trial.is_some() || s.sent.is_some() {
            return None;
        }
        let me = g.player().ok()?;
        let (who, model) = (me.entity().handle().ok()?, me.model().ok()?);
        let on = s.seen_on(g, &me, who).ok().filter(|on| s.wardrobe.is_whole(on, is_lead(g)))?;
        let own = s.before.iter().find(|b| b.0 == model).map_or(&[][..], |b| &b.1);
        let hair = lost_hair(&s.wardrobe, &on, look, own);
        let unseen = seen.gone(&on, &fast::drawn(&me)).into_iter().filter(|h| look.iter().any(|i| i.hash == *h)).collect();
        Some(Losses { on, hair, unseen })
    }

    /// Puts hair back on over whatever is worn now.
    pub fn restore_hair(&self, g: &Game<'_>, lost: &Losses) -> Answer {
        let items = {
            let s = self.0.borrow();
            let gives_way = |i: &&Item| !lost.hair.iter().any(|h| is_rival(&s.wardrobe, h.hash, i.hash));
            lost.on.iter().filter(gives_way).chain(&lost.hair).copied().collect()
        };
        self.restore(g, items, "Your hair")
    }

    /// Takes off what the game doesn't draw any more. Only then can it be put on anew.
    pub fn drop_unseen(&self, g: &Game<'_>, lost: &Losses) -> Answer {
        self.restore(g, lost.on.iter().filter(|i| !lost.unseen.contains(&i.hash)).copied().collect(), "What doesn't show any more")
    }

    /// What putting a piece on would change: what is worn without it, and what with it.
    pub fn outlook(&self, g: &Game<'_>, i: Item, mode: Mode) -> Option<(Vec<Item>, Change)> {
        let model = g.player().ok()?.model().ok()?;
        let female = is_female(g);
        let s = self.0.borrow();
        let (_, worn) = s.current(g).ok()?;
        let change = s.with(&worn, s.wardrobe.find(i.hash)?, i.variant, mode, model, female).ok()?;
        Some((worn, change))
    }

    /// Whether a change is on its way or something is being tried on.
    pub fn is_busy(&self) -> bool {
        let s = self.0.borrow();
        s.busy.is_some() || s.trial.is_some()
    }

    /// Whether a change is on its way.
    #[cfg(feature = "watch")]
    pub fn is_changing(&self) -> bool {
        self.0.borrow().busy.is_some()
    }

    /// Someone else dresses the player now, so what was sent before no longer counts.
    pub fn let_go(&self, g: &Game<'_>) {
        let sent = self.0.borrow_mut().sent.take();
        self.done_with(g, sent);
    }

    /// Whether the character has no clothes at all: a new one can come without any.
    pub fn is_bare(&self, g: &Game<'_>) -> bool {
        let s = self.0.borrow();
        s.current(g).is_ok_and(|(_, items)| !items.iter().any(|i| s.wardrobe.is_clothing(i.hash)))
    }

    /// Takes what the character has on now for something the player chose, to remember it.
    pub fn adopt(&self, g: &Game<'_>) -> bool {
        let Ok((who, model)) = subject(g) else { return false };
        let mut s = self.0.borrow_mut();
        let Some((_, items)) = s.current(g).ok().filter(|c| s.wardrobe.is_whole(&c.1, is_lead(g))) else { return false };
        s.dressed.retain(|d| d.0 != who);
        s.dressed.push((who, items.clone()));
        s.news = Some((model, Some(items)));
        true
    }

    /// Whether there is something to put back.
    pub fn has_changed(&self, g: &Game<'_>) -> bool {
        let model = g.player().and_then(|p| p.model());
        model.is_ok_and(|m| self.0.borrow().before.iter().any(|b| b.0 == m))
    }

    /// Back to what the player wore before the first change. `own` takes out what isn't theirs.
    pub fn put_back(&self, g: &Game<'_>, own: impl Fn(Vec<Item>) -> Vec<Item>) -> Answer {
        let (_, model) = subject(g).map_err(reason)?;
        let before = self.0.borrow().before.iter().find(|b| b.0 == model).map(|b| b.1.clone());
        let items = own(before.ok_or("nothing was changed")?);
        self.change(g, For::Own, |_, _, _| Ok((items, "Your own clothes".to_string())))
    }

    /// Loads everything the player wears anew and puts it on again.
    pub fn repair(&self, g: &Game<'_>) -> Answer {
        self.end_trial(g);
        let (who, _) = subject(g).map_err(reason)?;
        let known = {
            let mut s = self.0.borrow_mut();
            for (_, h) in core::mem::take(&mut s.holds) {
                sets::end(h.ticket);
            }
            // Clothes that are gone can't be asked for: what the mod put on last is better.
            s.dressed.iter().find(|d| d.0 == who).map(|d| d.1.clone())
        };
        self.change(g, For::Good, |_, worn, _| Ok((known.unwrap_or_else(|| worn.to_vec()), "Putting everything on again".to_string())))
    }

    /// The last change, once: the character, and what they wear now (`None`: their own clothes).
    pub fn take_news(&self) -> Option<(Model, Option<Vec<Item>>)> {
        self.0.borrow_mut().news.take()
    }

    /// The mod goes away. Returns the sets that have to stay: somebody wears clothes from them.
    pub fn release(&self, g: &Game<'_>) -> Vec<Ticket> {
        let mut s = self.0.borrow_mut();
        s.wish = s.next_job();
        s.before.clear();
        if let Ok((who, _)) = s.current(g) {
            // Not all that was put on the player stays on, so theirs is looked up.
            s.dressed.retain(|d| d.0 != who);
        }
        let used = s.sets_in_use(g);
        s.sent = None;
        // There is no later to wait for the outfit in, so it stays with the game.
        if let Some(t) = s.trial.take().filter(|t| !fast::same(&t.on, &t.real)) {
            fast::apply(t.home, t.who);
        }
        s.rules.restore();
        let stays = |set: &u16| used.as_ref().is_none_or(|u| u.contains(set));
        core::mem::take(&mut s.holds).into_iter().filter(|h| stays(&h.0)).map(|h| h.1.ticket).collect()
    }

    // --- Trying on ------------------------------------------------------------------------------

    /// Shows a piece or an outfit on the character. What was shown before stays on until it is
    /// loaded.
    pub fn try_on(&self, g: &Game<'_>, pick: Pick, mode: Mode) -> Answer {
        let (who, model) = subject(g).map_err(reason)?;
        let female = is_female(g);
        let mut s = self.0.borrow_mut();
        self.part(&mut s, g, who);
        // What the player really wants goes first.
        if s.busy.as_ref().is_some_and(|j| j.is_for != For::Trial) || s.trial.as_ref().is_some_and(|t| !t.over && t.what == pick) {
            return Ok(());
        }
        let (_, real) = s.current(g).map_err(reason)?;
        if !s.wardrobe.is_whole(&real, is_lead(g)) {
            return Err(CHANGING.to_string());
        }
        // The way back has all of the body in it.
        let real = if s.trial.is_none() && is_lead(g) { s.with_body(real, Some(who)) } else { real };
        let (items, what) = s.plan(&real, pick, mode, model, female)?;
        let items = in_their_styles(if is_lead(g) { s.with_body(items, Some(who)) } else { items }, &real);
        bed::get_dressed(g, s.lead);
        if s.trial.is_none() {
            self.lift(&mut s, g, &real);
            let home = fast::prepare(g, &real).map_err(reason)?;
            if home.items.len() != real.len() {
                // Never lose anything by looking at something else.
                home.outfit.release(g);
                return Err("the game couldn't put back all you wear, so this can't be tried on; Enter still wears it".to_string());
            }
            s.trial = Some(Trial {
                who,
                real: real.clone(),
                home: home.outfit,
                asked: 1,
                on: real.clone(),
                what: pick,
                phase: Phase::Loading,
                over: false,
            });
        }
        // This also stops the way back: what is on by now is known.
        let id = s.next_job();
        let Some(t) = s.trial.as_mut() else { return Ok(()) };
        t.what = pick;
        t.over = false;
        t.phase = Phase::On;
        if fast::same(&items, &t.on) {
            return Ok(());
        }
        if fast::same(&items, &real) {
            self.go_home(&mut s, g);
            return Ok(());
        }
        t.phase = Phase::Loading;
        self.hide_unseen(&mut s, g);
        let old = s.trial.as_ref().map_or_else(|| real.clone(), |t| t.on.clone());
        let job = Job { id, who, model, old, real, items, what, is_for: For::Trial };
        if let Err(why) = self.load(&mut s, g, job) {
            self.fail(&mut s, g, For::Trial, &why);
        }
        Ok(())
    }

    /// Something on trial that the game still doesn't draw goes, rather than stay until the next
    /// thing is loaded.
    fn hide_unseen(&self, s: &mut State, g: &Game<'_>) {
        let is_early = s.sent.as_ref().is_some_and(|x| g.now_ms() < x.at + SHOW_MS * 2);
        let Some(t) = s.trial.as_ref().filter(|t| !is_early && s.doubts < DOUBTS && fast::is_loaded(t.home)) else { return };
        let drawn = g.ped_from_handle(t.who).map(|p| fast::drawn(&p)).unwrap_or_default();
        let is_unseen = |i: &Item| !t.real.contains(i) && must_show(&s.wardrobe, i.hash) && !drawn.contains(&i.hash);
        if !t.on.iter().any(is_unseen) {
            return;
        }
        let (who, home, real) = (t.who, t.home, t.real.clone());
        if self.send(s, g, who, home, real.clone(), None) {
            if let Some(t) = s.trial.as_mut() {
                t.on = real;
            }
        }
    }

    /// Whether the character shows what they are meant to: nothing is on its way, on or off.
    pub fn is_settled(&self) -> bool {
        let s = self.0.borrow();
        s.busy.is_none() && s.trial.as_ref().is_none_or(|t| !t.over && t.phase == Phase::On)
    }

    /// What is being tried on, and how far that is.
    pub fn trial(&self) -> Option<(Pick, Phase)> {
        let s = self.0.borrow();
        let t = s.trial.as_ref().filter(|t| !t.over)?;
        Some((t.what, t.phase.clone()))
    }

    /// Back to what the player really wears.
    pub fn end_trial(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        let Some(t) = s.trial.as_mut().filter(|t| !t.over) else { return };
        t.over = true;
        let real = t.real.clone();
        if s.busy.as_ref().is_some_and(|j| j.is_for == For::Trial && !fast::same(&j.items, &real)) {
            s.next_job();
        }
        self.go_home(&mut s, g);
    }

    /// Puts the real clothes back on as soon as they are loaded; until then, what is on stays on.
    /// A change on its way sees to it by itself.
    fn go_home(&self, s: &mut State, g: &Game<'_>) {
        let Some(t) = s.trial.as_ref().filter(|_| s.busy.is_none()) else { return };
        let (who, home, real, on) = (t.who, t.home, t.real.clone(), t.on.clone());
        let model = g.ped_from_handle(who).and_then(|p| p.model().ok()).filter(|_| !fast::same(&on, &real));
        let is_ready = model.is_none() || fast::is_loaded(home);
        if is_ready || t.asked > TRIES {
            if !is_ready {
                viper::log!("the clothes to go back to don't load");
            } else if model.is_some() && self.send(s, g, who, home, real.clone(), None) {
                if let Some(t) = s.trial.as_mut() {
                    t.on = real;
                }
            }
            if s.trial.as_ref().is_some_and(|t| t.over) {
                self.close_trial(s, g);
            }
            return;
        }
        let (Some(model), id) = (model, s.next_job()) else { return };
        let job =
            Job { id, who, model, old: on, real: real.clone(), items: real, what: "Your clothes back".to_string(), is_for: For::Trial };
        s.busy = Some(job.clone());
        self.later(
            g,
            &job.clone(),
            STREAM_MS,
            move |_| fast::is_loaded(home),
            move |me, s, g, loaded| {
                if s.is_old(&job) {
                    return Ok(());
                }
                s.busy = None;
                if !loaded {
                    me.ask_again(s, g);
                }
                me.go_home(s, g);
                Ok(())
            },
        );
    }

    /// Asks for the real clothes once more.
    fn ask_again(&self, s: &mut State, g: &Game<'_>) {
        let Some(t) = s.trial.as_mut() else { return };
        t.asked += 1;
        let (real, old) = (t.real.clone(), t.home);
        viper::log!("the clothes to go back to take long; asking again");
        s.hold_sets(&real);
        self.lift(s, g, &real);
        let Ok(ready) = fast::prepare(g, &real) else { return };
        let is_all = ready.items.len() == real.len();
        if let Some(t) = s.trial.as_mut().filter(|_| is_all) {
            t.home = ready.outfit;
        }
        if is_all { old } else { ready.outfit }.release(g);
    }

    /// The player may be somebody else by now: then whoever was trying something on gets their own
    /// clothes back, and that ends it.
    fn part(&self, s: &mut State, g: &Game<'_>, who: ScriptHandle) {
        if s.trial.as_ref().is_none_or(|t| t.who == who) {
            return;
        }
        let Some(t) = s.trial.take() else { return };
        let sent = if s.sent.as_ref().is_some_and(|x| x.who == t.who) { s.sent.take() } else { None };
        self.done_with(g, sent);
        if s.busy.as_ref().is_some_and(|j| j.is_for == For::Trial) {
            s.next_job();
        }
        if !fast::is_loaded(t.home) {
            s.lifted_until = s.lifted_until.max(g.now_ms() + STREAM_MS);
        }
        g.when(
            STREAM_MS,
            move |_| fast::is_loaded(t.home),
            move |g, loaded| {
                if loaded {
                    fast::apply(t.home, t.who);
                }
                g.after(FREE_MS, move |g| {
                    t.home.release(g);
                    Ok(())
                });
                Ok(())
            },
        );
    }

    /// Ends trying on, whatever is on.
    fn close_trial(&self, s: &mut State, g: &Game<'_>) {
        let Some(t) = s.trial.take() else { return };
        match s.sent.as_mut().filter(|x| x.outfit == t.home) {
            // Needed until they are on.
            Some(x) => x.is_spare = true,
            None => self.free(g, t.home),
        }
    }

    /// A change that can't go on. While something is tried on, the menu shows why.
    fn fail(&self, s: &mut State, g: &Game<'_>, is_for: For, why: &str) {
        viper::log!("not worn: {why}");
        if matches!(is_for, For::Good | For::Own) {
            tell(g, why);
        }
        if let Some(t) = s.trial.as_mut() {
            t.phase = Phase::Misfit(why.to_string());
        }
        self.go_home(s, g);
    }

    // --- Sending ----------------------------------------------------------------------------------

    /// Has the game keep all of these clothes on together, whatever its rules say, for as long as they are on.
    /// Has to come before it starts to put them together.
    fn lift(&self, s: &mut State, g: &Game<'_>, items: &[Item]) {
        if !s.adds {
            return;
        }
        s.lifted_until = g.now_ms() + LIFTED_MS;
        let kinds: Vec<u32> = items.iter().filter_map(|i| s.kind_of(*i)).collect();
        // As long as they are lifted, somebody waits to put them back.
        let is_awaited = s.rules.is_lifted();
        let n = s.rules.lift(&kinds);
        if n == 0 {
            return;
        }
        viper::log!("lifted {n} of the game's rules on what goes together");
        if !core::mem::replace(&mut s.has_added, true) {
            keeper::LAYERS.run(g, || true);
        }
        if is_awaited {
            return;
        }
        let me = self.clone();
        g.every(STEP_MS, move |g| {
            let Ok(mut s) = me.0.try_borrow_mut() else { return Ok(Flow::Continue) };
            // The clothes to go back to load in the background.
            let is_needed = g.now_ms() < s.lifted_until
                || s.busy.is_some()
                || s.sent.is_some()
                || s.trial.as_ref().is_some_and(|t| !fast::is_loaded(t.home));
            if is_needed || g.now_ms() < s.rules_at {
                return Ok(Flow::Continue);
            }
            s.rules_at = g.now_ms() + RULES_MS;
            // What is on can't always be told.
            let worn = if s.adds { s.kinds_worn(g) } else { Some(Vec::new()) };
            let Some(worn) = worn else { return Ok(Flow::Continue) };
            let before = s.rules.count();
            s.rules.keep(&worn);
            let left = s.rules.count();
            if left != before {
                viper::log!("the game's rules are back, but for {left} on what is on together");
            }
            Ok(if left == 0 { Flow::Stop } else { Flow::Continue })
        });
    }

    /// Puts loaded clothes on, and looks after them until they are on. `job` is what they are for, or
    /// `None` for the way back.
    fn send(&self, s: &mut State, g: &Game<'_>, who: ScriptHandle, outfit: Outfit, items: Vec<Item>, job: Option<Job>) -> bool {
        let Some(p) = g.ped_from_handle(who) else { return false };
        let before = s.on(g, &p, who);
        self.lift(s, g, &items);
        if !fast::apply(outfit, who) {
            return false;
        }
        let on = before.clone().unwrap_or_default();
        let mut earlier = Vec::new();
        if let Some(mut x) = s.sent.take() {
            if x.who == who {
                earlier = core::mem::take(&mut x.earlier);
                earlier.push(core::mem::take(&mut x.items));
            }
            self.done_with(g, Some(x));
        }
        earlier.extend(before);
        // Older ones can't be on any more.
        earlier.drain(..earlier.len().saturating_sub(EARLIER));
        s.sends += 1;
        let (id, at, rivals) = (s.sends, g.now_ms(), s.rivals(&items));
        s.sent = Some(Sent {
            id,
            who,
            items,
            outfit,
            is_spare: job.is_some(),
            job,
            at,
            tries: TRIES,
            earlier,
            rivals,
            was_short: false,
            was_bare: false,
            was_on: false,
            on,
            look_at: at + STEP_MS * 2,
        });
        let me = self.clone();
        g.every(STEP_MS, move |g| {
            let Ok(mut s) = me.0.try_borrow_mut() else { return Ok(Flow::Continue) };
            if s.sent.as_ref().is_none_or(|x| x.id != id) {
                return Ok(Flow::Stop);
            }
            if me.look_after(&mut s, g) {
                return Ok(Flow::Continue);
            }
            let sent = s.sent.take();
            me.done_with(g, sent);
            Ok(Flow::Stop)
        });
        true
    }

    /// Looks how far the clothes sent last are, and sends them again if they got lost. Gives whether
    /// to go on looking.
    fn look_after(&self, s: &mut State, g: &Game<'_>) -> bool {
        let now = g.now_ms();
        let Some((who, at)) = s.sent.as_ref().filter(|x| now >= x.look_at).map(|x| (x.who, x.at)) else { return s.sent.is_some() };
        let Some(p) = g.ped_from_handle(who) else { return false };
        if bones::was_short() {
            // The game itself added something to it.
            let wish = s.sent.as_ref().and_then(|x| x.job.clone());
            if let Some(wish) = wish.filter(|j| j.can_go_back() && s.busy.is_none() && !s.is_old(j)) {
                self.take_back(s, g, wish, "that is more than the game can handle");
                return true;
            }
        }
        // Can't be told right now.
        let Some(on) = s.on(g, &p, who) else { return now < at + STREAM_MS };
        let w = s.wardrobe.clone();
        // What of a body the clothes push off by the game's rules is not missing.
        let covered = match s.sent.as_ref().filter(|x| x.items.iter().any(|i| !on.contains(i))) {
            Some(x) => s.covered(&x.items),
            None => Vec::new(),
        };
        let Some(x) = s.sent.as_mut() else { return false };
        x.items = as_they_are(core::mem::take(&mut x.items), &on, |h| w.is_listed(h));
        let want: Vec<Item> = x.items.iter().copied().filter(|i| on.contains(i) || !covered.contains(i)).collect();
        let outcome = outcome(&on, &want, &x.earlier, |a, b| x.rivals.contains(&(*a, *b)) || x.rivals.contains(&(*b, *a)));
        x.on.clone_from(&on);
        x.was_on |= outcome == Outcome::On;
        x.look_at = now + STEP_MS * 2;
        // All but parts of the body are on. Sending all of it again and again only makes the character flicker.
        if let Some(lost) = only_parts(&on, &want, |h| w.is_listed(h)) {
            let is_early = now < x.at + if x.was_bare { SURE_MS } else { SHOW_MS * 2 };
            if is_early || now < x.at + STREAM_MS && is_crowded(&p) {
                return true;
            }
            // Their own head or body is back in place of somebody else's: that was another mod, which stops after a
            // few times. Going without would leave a mix of two people.
            let is_undone = is_borrowed(&lost, &s.lent) && !fast::having(&p, |h| s.own.iter().any(|o| o.0.hash == h)).is_empty();
            if x.tries > 0 && (!core::mem::replace(&mut x.was_bare, true) || is_undone) {
                fast::log_difference(&on, &want);
                return x.again(now);
            }
            if is_undone {
                // The keeper goes on from here.
                return false;
            }
            self.go_without(s, g, &p, lost);
            return true;
        }
        if outcome == Outcome::Behind {
            if now < x.at + SHOW_MS {
                return true;
            }
            if x.tries > 0 && now < x.at + STREAM_MS && is_crowded(&p) {
                x.look_at = now + REST_MS;
                return true;
            }
            fast::log_difference(&on, &x.items);
            if x.tries > 0 {
                return x.again(now);
            }
        }
        // Someone else dresses the character now, like a mission.
        let is_foreign = |i: &&Item| !x.items.contains(i) && w.is_clothing(i.hash);
        if on.iter().filter(is_foreign).count() > 1 {
            return now < x.at + SURE_MS;
        }
        match outcome {
            Outcome::LeftOut(pairs) => {
                // They may come a moment later.
                if now < x.at + if x.was_short { LEFT_OUT_MS } else { SHOW_MS * 2 } {
                    return true;
                }
                fast::log_difference(&on, &x.items);
                if !core::mem::replace(&mut x.was_short, true) {
                    return x.again(now);
                }
                // Something that was on before is only gone because of the other one. Something new may
                // just not show on this character: the rules are lifted.
                let is_known = |i: &Item| !s.adds || x.earlier.iter().any(|e| e.contains(i));
                let pairs: Vec<_> = pairs.into_iter().map(|(item, stays)| (item, is_known(&item).then_some(stays))).collect();
                pairs.into_iter().fold(true, |goes_on, (item, stays)| self.settle(s, g, item, stays) && goes_on)
            }
            _ => {
                x.look_at = now + REST_MS;
                if now < x.at + SURE_MS {
                    return true;
                }
                if outcome == Outcome::On {
                    x.log_rivals(&fast::drawn(&p));
                }
                // However often it was sent.
                let missing = if x.was_on || x.job.is_none() { None } else { never_came(&on, &want, &x.earlier, |h| w.adds_up(h) && !is_default_underwear(h)) };
                missing.is_some_and(|item| self.settle(s, g, item, None))
            }
        }
    }

    /// Parts of a body the game doesn't put on, whatever it gets: this character goes without them from now on.
    /// Something of their own takes their place, if there is.
    fn go_without(&self, s: &mut State, g: &Game<'_>, p: &Ped<'_>, parts: Vec<Item>) {
        s.log_parts(p, &parts);
        let Some(x) = s.sent.as_mut() else { return };
        x.items.retain(|i| !parts.contains(i));
        let (who, items) = (x.who, x.items.clone());
        let job = x.job.as_mut().map(|job| {
            job.items.clone_from(&items);
            job.clone()
        });
        if let Some(t) = s.trial.as_mut().filter(|t| t.who == who) {
            t.on.retain(|i| !parts.contains(i));
            t.real.retain(|i| !parts.contains(i));
        }
        s.lack(who, parts.into_iter());
        if let Some(job) = job.filter(|j| j.is_for != For::Trial) {
            s.note(g, &job);
        }
    }

    /// A piece isn't on, because of another one that stays or because the game doesn't show it, so it
    /// is off, unless the character would be bare without it: then they get back what they wore before.
    /// Gives whether to go on looking.
    fn settle(&self, s: &mut State, g: &Game<'_>, item: Item, stays: Option<Item>) -> bool {
        let Some(x) = s.sent.as_mut().filter(|x| x.items.contains(&item)) else { return true };
        let rest: Vec<Item> = x.items.iter().copied().filter(|i| *i != item).collect();
        let is_bare = s.wardrobe.bares(&x.items, &rest);
        let wish = x.job.clone().filter(|j| is_bare && j.can_go_back());
        if let Some(stays) = stays {
            // Others of the same kinds may: some pieces just don't fit this character.
            s.apart.insert(pair(item, stays));
        }
        let Some(wish) = wish else {
            self.lose(s, g, item, stays);
            return true;
        };
        // A newer change is on its way.
        if s.busy.is_some() || s.is_old(&wish) {
            return false;
        }
        self.take_back(s, g, wish, &s.why_off(stays));
        true
    }

    /// Puts on again what the character wore before a change that didn't work, and says why.
    fn take_back(&self, s: &mut State, g: &Game<'_>, job: Job, why: &str) {
        if job.is_for == For::Trial {
            return self.fail(s, g, For::Trial, why);
        }
        if job.is_for != For::Kept {
            tell(g, &format!("{why}, so your clothes are back"));
        }
        let id = s.next_job();
        s.wish = id;
        let back = Job { id, old: job.items, items: job.real.clone(), what: "Your clothes back".to_string(), ..job };
        let is_for = back.is_for;
        if let Err(e) = self.load(s, g, back) {
            self.fail(s, g, is_for, &e);
        }
    }

    /// A piece that was to be on is off for good.
    fn lose(&self, s: &mut State, g: &Game<'_>, item: Item, stays: Option<Item>) {
        let Some(x) = s.sent.as_mut() else { return };
        let other = stays.map_or(String::new(), |s| format!(", {:08X} on", s.hash));
        viper::log!("{:08X} style {:08X} stays off{other}", item.hash, item.variant);
        x.items.retain(|i| *i != item);
        let (who, items) = (x.who, x.items.clone());
        let Some(job) = x.job.as_mut() else { return };
        job.items.clone_from(&items);
        let job = job.clone();
        match job.is_for {
            For::Trial => {
                let why = s.why_off(stays);
                if let Some(t) = s.trial.as_mut().filter(|t| t.who == who) {
                    t.on = items;
                    // It may be in another style than the one that was picked.
                    if matches!(t.what, Pick::Piece(p) if p.hash == item.hash) {
                        t.phase = Phase::Misfit(why);
                    }
                }
            }
            For::Kept => {
                // The next body gets another try.
                s.lack(who, [item].into_iter());
                s.note(g, &job);
            }
            For::Good | For::Own => {
                s.note(g, &job);
                let name = |i: Item| s.wardrobe.find(i.hash).map_or("Something", |p| &p.label);
                let name_of = name(item);
                tell(
                    g,
                    &match stays {
                        Some(stays) => format!("{name_of} came off, because the game doesn't keep it on together with {}", name(stays)),
                        None => format!("{name_of} doesn't show on your character, so it is off again"),
                    },
                );
            }
        }
    }

    /// Lets go of clothes that were sent, a little later: the game may still be putting them on.
    fn done_with(&self, g: &Game<'_>, sent: Option<Sent>) {
        if let Some(x) = sent.filter(|x| x.is_spare) {
            self.free(g, x.outfit);
        }
    }

    fn free(&self, g: &Game<'_>, outfit: Outfit) {
        let me = self.clone();
        g.after(FREE_MS, move |g| {
            outfit.release(g);
            if let Ok(mut s) = me.0.try_borrow_mut() {
                s.drop_sets(g);
            }
            Ok(())
        });
    }

    // --- Changing -------------------------------------------------------------------------------

    /// Works out the new clothes with `edit(state, worn, character) -> (clothes, what it is about)`
    /// and starts changing into them. A change still on its way is dropped: the newest one wins.
    fn change(&self, g: &Game<'_>, is_for: For, edit: impl FnOnce(&State, &[Item], Model) -> Answer<(Vec<Item>, String)>) -> Answer {
        let (_, model) = subject(g).map_err(reason)?;
        let mut s = self.0.borrow_mut();
        let (who, real) = s.current(g).map_err(reason)?;
        // Only the kept clothes don't build on what is on now.
        let is_whole = s.wardrobe.is_whole(&real, is_lead(g));
        if !is_whole && is_for != For::Kept {
            return Err(CHANGING.to_string());
        }
        let (mut items, what) = edit(&s, &real, model)?;
        if let Some(female) = female_lead(model) {
            // Only the way back to their own clothes ends what is borrowed.
            if is_for == For::Good {
                items = s.with_body(items, Some(who));
            }
            items = s.wardrobe.with_underwear(items, female);
        }
        let items = in_their_styles(items, &real);
        // Whoever gets changed is not in their clothes for bed any more.
        bed::get_dressed(g, s.lead);
        self.part(&mut s, g, who);
        if is_whole {
            if !s.before.iter().any(|b| b.0 == model) {
                s.before.push((model, real.clone()));
            }
            s.previous = real.clone();
        }
        let id = s.next_job();
        s.wish = id;
        let tried = s.trial.as_ref();
        let shown = tried.is_some_and(|t| !matches!(t.phase, Phase::Misfit(_)) && fast::same(&t.on, &items));
        let old = tried.filter(|_| !shown).map_or_else(|| real.clone(), |t| t.on.clone());
        let job = Job { id, who, model, old, real, items, what, is_for };
        if shown {
            // Already on, to look at, or about to be.
            s.note(g, &job);
            self.close_trial(&mut s, g);
            if let Some(x) = s.sent.as_mut().filter(|x| x.who == who && fast::same(&x.items, &job.items)) {
                x.job = Some(job.clone());
            }
            if s.can_see(g, &job) {
                self.check(&s, g, job, DRAW_MS);
            }
            return Ok(());
        }
        let done = self.load(&mut s, g, job);
        if done.is_err() {
            self.go_home(&mut s, g);
        }
        done
    }

    /// Loads the sets the new clothes come with, then goes on with [`stream`](Self::stream).
    fn load(&self, s: &mut State, g: &Game<'_>, job: Job) -> Answer {
        let needs = s.hold_sets(&job.items);
        // One whose set the game refuses is not worth waiting for.
        let is_in = |n: &(Ticket, Vec<u32>)| sets::is_refused(n.0) || sets::ready(n.0) && catalog::lists(&n.1);
        let left = needs.iter().filter(|n| !is_in(n)).count();
        if left == 0 {
            return self.stream(s, g, job);
        }
        viper::log!("{}: waiting for {left} clothing sets", job.what);
        s.busy = Some(job.clone());
        self.later(
            g,
            &job.clone(),
            SET_LOAD_MS,
            move |_| needs.iter().all(is_in),
            move |me, s, g, loaded| {
                if s.is_old(&job) {
                    s.drop_sets(g);
                    return Ok(());
                }
                s.busy = None;
                if !loaded {
                    viper::log!("{}: not every clothing set loaded in time", job.what);
                }
                me.stream(s, g, job)
            },
        );
        Ok(())
    }

    /// Streams the clothes in, then goes on with [`show`](Self::show).
    fn stream(&self, s: &mut State, g: &Game<'_>, mut job: Job) -> Answer {
        if g.ped_from_handle(job.who).is_none() {
            return Err(reason(Error::EntityGone));
        }
        // Now that all of it is loaded.
        job.items = in_their_styles(job.items, &job.old);
        // Looking at something that isn't there would show the character without clothes.
        let empty = |i: &&Item| !job.old.contains(i) && must_show(&s.wardrobe, i.hash) && catalog::shape(i.hash, i.variant).is_none();
        if let Some(i) = job.items.iter().find(empty) {
            viper::log!("{}: nothing to draw for {:08X} style {:08X}", job.what, i.hash, i.variant);
            if job.is_for == For::Trial {
                return Err("the game has no shape of this for your character".to_string());
            }
        }
        self.lift(s, g, &job.items);
        let ready = fast::prepare(g, &job.items).map_err(reason)?;
        let (took, refused): (Vec<Item>, Vec<Item>) = job.items.iter().partition(|i| ready.items.contains(i));
        // Kept clothes also go on somebody bare: their body has to come with them.
        let body = if job.is_for == For::Kept { &job.items } else { &job.old };
        if let Some(why) = refusal(body, &job.old, &job.items, &took, |h| s.wardrobe.is_body(h)) {
            ready.outfit.release(g);
            return Err(why.to_string());
        }
        if job.is_for == For::Kept {
            // Refused though the game has it loaded: asking again would change nothing.
            s.lack(job.who, refused.into_iter().filter(|i| catalog::lists(&[i.hash])));
        }
        job.items = took;
        if fast::is_loaded(ready.outfit) {
            return self.show(s, g, job, &ready);
        }
        s.busy = Some(job.clone());
        let outfit = ready.outfit;
        self.later(
            g,
            &job.clone(),
            STREAM_MS,
            move |_| fast::is_loaded(outfit),
            move |me, s, g, loaded| {
                if s.is_old(&job) {
                    outfit.release(g);
                    s.drop_sets(g);
                    return Ok(());
                }
                s.busy = None;
                if !loaded {
                    outfit.release(g);
                    return Err("the clothes didn't load in time".to_string());
                }
                me.show(s, g, job, &ready)
            },
        );
        Ok(())
    }

    /// Puts loaded clothes on, if they aren't too much for the game.
    fn show(&self, s: &mut State, g: &Game<'_>, job: Job, ready: &Ready) -> Answer {
        bones::install();
        palettes::install();
        let hashes: Vec<u32> = job.items.iter().map(|i| i.hash).collect();
        let count = bones::count(ready.outfit, &hashes);
        s.counts = count.is_some();
        if let Some(c) = count {
            let fits = c.fits(bones::is_installed(), palettes::is_installed());
            if !fits || cfg!(feature = "watch") {
                let (what, bones, unique) = (&job.what, c.bones, c.unique);
                viper::log!("{what}: {bones} bones ({unique} without copies) in {} parts, {} shapes, fits: {fits}", c.parts, c.shapes);
            }
            if !fits {
                ready.outfit.release(g);
                return Err(TOO_MUCH.to_string());
            }
        }
        self.offer(s, g, job, ready.outfit, g.now_ms() + OFFERS_MS)
    }

    /// Gives loaded clothes to the game until it takes them. It can be too busy for that for a moment.
    fn offer(&self, s: &mut State, g: &Game<'_>, job: Job, outfit: Outfit, until: u64) -> Answer {
        let Some(p) = g.ped_from_handle(job.who) else {
            outfit.release(g);
            return Err(reason(Error::EntityGone));
        };
        let is_last = g.now_ms() >= until;
        // Only if the list of what is drawn makes sense before the change does it say something
        // after it.
        let can_see = s.can_see(g, &job);
        let is_taken = (is_last || !is_crowded(&p)) && self.send(s, g, job.who, outfit, job.items.clone(), Some(job.clone()));
        if !is_taken && !is_last {
            s.make_room(&p);
            s.busy = Some(job.clone());
            self.later(
                g,
                &job.clone(),
                OFFER_MS,
                |_| false,
                move |me, s, g, _| {
                    if s.is_old(&job) {
                        outfit.release(g);
                        s.drop_sets(g);
                        return Ok(());
                    }
                    s.busy = None;
                    me.offer(s, g, job, outfit, until)
                },
            );
            return Ok(());
        }
        if !is_taken {
            outfit.release(g);
            s.refused |= job.is_for == For::Kept;
            return Err(s.why_refused(g, &p, &job).to_string());
        }
        s.busy = None;
        if job.is_for == For::Trial {
            if let Some(t) = s.trial.as_mut() {
                t.on = job.items.clone();
                t.phase = Phase::On;
            }
        } else {
            s.note(g, &job);
            self.close_trial(s, g);
        }
        if can_see {
            let wait = if job.is_for == For::Trial { TRIAL_DRAW_MS } else { DRAW_MS };
            self.check(s, g, job, wait);
        }
        Ok(())
    }

    /// Makes sure the game draws the new clothes: a piece it can't draw leaves the character bare
    /// where it should be. Then what they wore before comes back.
    fn check(&self, s: &State, g: &Game<'_>, job: Job, wait: u64) {
        let is_new = |i: &&Item| !job.old.contains(i) && must_show(&s.wardrobe, i.hash);
        let new: Vec<Item> = job.items.iter().filter(is_new).copied().collect();
        if new.is_empty() || job.is_for != For::Trial && fast::same(&job.items, &job.real) {
            return;
        }
        let (who, look) = (job.who, new.clone());
        let drawn = move |g: &Game<'_>| {
            let Some(p) = g.ped_from_handle(who) else { return true };
            let drawn = fast::drawn(&p);
            look.iter().all(|i| drawn.contains(&i.hash))
        };
        self.later(g, &job.clone(), wait, drawn, move |me, s, g, ok| {
            // Something new may have had to go again.
            let is_gone = |t: &Trial| job.is_for == For::Trial && !new.iter().all(|i| t.on.contains(i));
            if s.is_old(&job) || s.trial.as_ref().is_some_and(is_gone) {
                return Ok(());
            }
            if ok {
                s.doubts = 0;
                return Ok(());
            }
            // There is only something to see once they have been on for a moment, without anything
            // being tried on over them.
            let is_early = s.sent.as_ref().is_some_and(|x| x.who == who && g.now_ms() < x.at + SURE_MS);
            if is_early || s.trial.as_ref().is_some_and(|t| t.who == who && !fast::same(&t.on, &job.items)) {
                me.check(s, g, job, LOOK_MS);
                return Ok(());
            }
            let worn = g.ped_from_handle(who).and_then(|p| s.on(g, &p, who)).unwrap_or_default();
            if !new.iter().all(|i| worn.contains(i)) {
                return Ok(());
            }
            s.doubts += 1;
            viper::log!("{}: the game doesn't draw all of it", job.what);
            let why = if job.is_for == For::Trial { UNSEEN } else { "that doesn't show on your character" };
            me.take_back(s, g, job, why);
            Ok(())
        });
    }

    /// Runs `then` once `cond` holds, a newer change came or `timeout` has passed.
    fn later(
        &self,
        g: &Game<'_>,
        job: &Job,
        timeout: u64,
        mut cond: impl FnMut(&Game<'_>) -> bool + 'static,
        then: impl FnOnce(&Dresser, &mut State, &Game<'_>, bool) -> Answer + 'static,
    ) {
        let (me, state, job, is_for) = (self.clone(), self.clone(), job.clone(), job.is_for);
        let old = move || state.0.try_borrow().is_ok_and(|s| s.is_old(&job));
        g.when(
            timeout,
            move |g| old() || cond(g),
            move |g, ok| {
                // Nothing else runs while a timer does, so this always works; it must not end the
                // game if that ever changes.
                let Ok(mut s) = me.0.try_borrow_mut() else { return Ok(()) };
                if let Err(why) = then(&me, &mut s, g, ok) {
                    me.fail(&mut s, g, is_for, &why);
                }
                Ok(())
            },
        );
    }
}

/// What the character lost of the kept clothes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Losses {
    /// What they really have on.
    pub on: Vec<Item>,
    /// Hair and beards that are off, or that the character's own took the place of.
    pub hair: Vec<Item>,
    /// What is on but not drawn any more.
    pub unseen: Vec<u32>,
}

/// What the game has drawn while the same things were on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    on: Vec<u32>,
    drawn: Vec<u32>,
}

impl Seen {
    /// What was drawn before and isn't any more, though nothing else was put on or taken off.
    fn gone(&mut self, on: &[Item], drawn: &[u32]) -> Vec<u32> {
        let mut now: Vec<u32> = on.iter().map(|i| i.hash).collect();
        now.sort_unstable();
        if now != self.on {
            *self = Seen { on: now, drawn: Vec::new() };
        }
        // With next to nothing drawn, it is the character that isn't in the picture.
        if self.on.iter().filter(|h| drawn.contains(h)).count() < 3 {
            return Vec::new();
        }
        let new = drawn.iter().filter(|h| self.on.contains(h) && !self.drawn.contains(h)).copied().collect::<Vec<_>>();
        self.drawn.extend(new);
        self.drawn.iter().filter(|h| !drawn.contains(h)).copied().collect()
    }
}

/// Whether one hairstyle or beard takes the place of the other.
fn is_rival(w: &Wardrobe, a: u32, b: u32) -> bool {
    let (Some(a), Some(b)) = (w.find(a), w.find(b)) else { return false };
    a.kind == b.kind || a.slot() == Some(Slot::Hairdo) && b.slot() == Some(Slot::Hairdo)
}

/// The hair and beards of `look` that are not on. If there is another one the character doesn't have
/// by themselves, somebody chose that, like at the barber's. A hat may hide hair.
fn lost_hair(w: &Wardrobe, on: &[Item], look: &[Item], own: &[Item]) -> Vec<Item> {
    let is_hair = |i: &&Item| w.find(i.hash).is_some_and(|p| matches!(p.shelf(), Some(Shelf::Hair | Shelf::Beards)));
    let covers = |i: &Item| w.find(i.hash).and_then(|p| p.slot()).is_some_and(|s| matches!(s, Slot::Hat | Slot::Helmet | Slot::Bandana | Slot::Mask));
    let is_covered = on.iter().any(covers);
    let is_off = |i: &&Item| {
        if on.iter().any(|o| o.hash == i.hash) {
            return false;
        }
        let mut others = on.iter().filter(|o| is_rival(w, i.hash, o.hash)).peekable();
        if others.peek().is_none() {
            return !is_covered;
        }
        others.all(|o| own.iter().any(|x| x.hash == o.hash) || w.find(o.hash).is_some_and(|p| p.group != Group::Own))
    };
    look.iter().filter(is_hair).filter(is_off).copied().collect()
}

/// Two pieces, whichever comes first.
fn pair(a: Item, b: Item) -> (u32, u32) {
    (a.hash.min(b.hash), a.hash.max(b.hash))
}

/// Why a change must not go ahead, given the pieces the game took of `items`. Those of `body` that
/// belong to the character's body must be among them.
fn refusal(body: &[Item], old: &[Item], items: &[Item], took: &[Item], is_body: impl Fn(u32) -> bool) -> Option<&'static str> {
    let refused = |i: &&Item| !took.contains(i);
    if items.iter().filter(refused).any(|i| body.contains(i) && is_body(i.hash)) {
        return Some("the game refused a part of your character's body, so nothing was changed");
    }
    // Of an outfit, the rest can still go on; a single piece is all there is.
    let new = |i: &&Item| !old.contains(i);
    (items.iter().any(|i| new(&i)) && !took.iter().any(|i| new(&i)))
        .then_some("the game doesn't have this loaded right now, or it doesn't fit")
}

/// What became of `want`, given what is `on` now and what was on before. `clash` tells whether the game
/// wouldn't have two pieces on together.
fn outcome(on: &[Item], want: &[Item], earlier: &[Vec<Item>], clash: impl Fn(&Item, &Item) -> bool) -> Outcome {
    let is_old = |i: &Item| !want.contains(i) && earlier.iter().any(|e| e.contains(i));
    if on.iter().any(is_old) {
        return Outcome::Behind;
    }
    let off: Vec<&Item> = want.iter().filter(|i| !on.contains(i)).collect();
    if off.is_empty() {
        return Outcome::On;
    }
    let for_another = |i: &Item| on.iter().find(|o| want.contains(o) && clash(i, o)).map(|o| (*i, *o));
    let left_out: Vec<(Item, Item)> = off.iter().filter_map(|i| for_another(i)).collect();
    if left_out.len() < off.len() && earlier.iter().any(|e| fast::same(e, on)) {
        return Outcome::Behind;
    }
    if left_out.is_empty() {
        Outcome::Other
    } else {
        Outcome::LeftOut(left_out)
    }
}

/// Something new in `want` that isn't on although nothing older is in its place any more. `counts` tells
/// which pieces have to be there: the game takes some off by itself, like hair under a hat.
fn never_came(on: &[Item], want: &[Item], earlier: &[Vec<Item>], counts: impl Fn(u32) -> bool) -> Option<Item> {
    let was_before = |i: &Item| earlier.iter().any(|e| e.contains(i));
    if on.iter().any(|i| !want.contains(i) && was_before(i)) {
        return None;
    }
    // In another style, it is there.
    let is_off = |i: &&Item| !on.iter().any(|o| o.hash == i.hash);
    want.iter().filter(is_off).find(|i| !was_before(i) && counts(i.hash)).copied()
}

/// What is missing of `want`, if all of that are parts of a body, and nothing is on that shouldn't be. `is_choice`
/// tells which pieces the player can choose in the menu.
fn only_parts(on: &[Item], want: &[Item], is_choice: impl Fn(u32) -> bool) -> Option<Vec<Item>> {
    let lost: Vec<Item> = want.iter().copied().filter(|i| !on.contains(i)).collect();
    let is_fine = !lost.is_empty() && lost.iter().all(|i| !is_choice(i.hash)) && on.iter().all(|i| want.contains(i));
    is_fine.then_some(lost)
}

/// Whether one of the parts nobody can do without is among `parts`, and from somebody else. `lent` has the kinds.
fn is_borrowed(parts: &[Item], lent: &[(Item, u32)]) -> bool {
    lent.iter().any(|l| guise::NEEDED.contains(&l.1) && parts.iter().any(|i| i.hash == l.0.hash))
}

/// `items` with all that is borrowed among them, each part in place of others of its kind, and with one of `own`
/// where nothing of its kind is left. What this body does without (`lacks`) stays out. `kinds_of` tells the kinds
/// of pieces, as far as the game has them.
fn with_body(
    mut items: Vec<Item>,
    lent: &[(Item, u32)],
    own: &[(Item, u32)],
    lacks: &[Item],
    kinds_of: impl Fn(&[u32]) -> Vec<Option<u32>>,
) -> Vec<Item> {
    let is_out = |i: &Item| lacks.iter().any(|l| l.hash == i.hash);
    let has = |i: &Item| items.iter().any(|o| o.hash == i.hash);
    let is_there = |kind: u32| lent.iter().chain(own).any(|p| p.1 == kind && has(&p.0));
    if lent.iter().all(|p| is_out(&p.0) || has(&p.0)) && own.iter().all(|p| is_there(p.1)) {
        return items;
    }
    let known = |i: &Item| lent.iter().chain(own).find(|p| p.0.hash == i.hash).map(|p| p.1);
    let found = kinds_of(&items.iter().map(|i| i.hash).collect::<Vec<_>>());
    let mut kinds: Vec<Option<u32>> = items.iter().zip(found).map(|(i, k)| k.or_else(|| known(i))).collect();
    let missing: Vec<(Item, u32)> = lent.iter().copied().filter(|p| !is_out(&p.0) && !items.iter().any(|i| i.hash == p.0.hash)).collect();
    for at in (0..items.len()).rev() {
        let is_lent = lent.iter().any(|p| p.0.hash == items[at].hash);
        if !is_lent && missing.iter().any(|p| Some(p.1) == kinds[at]) {
            items.remove(at);
            kinds.remove(at);
        }
    }
    for (item, kind) in missing {
        items.push(item);
        kinds.push(Some(kind));
    }
    // Without any of them it is not known what this is.
    if own.iter().any(|p| kinds.contains(&Some(p.1))) {
        let gone = own.iter().filter(|p| !kinds.contains(&Some(p.1)) && !is_out(&p.0));
        items.extend(gone.map(|p| p.0));
    }
    items
}

impl State {
    /// `items` with all that belongs to the body of the main character the player is.
    fn with_body(&self, items: Vec<Item>, who: Option<ScriptHandle>) -> Vec<Item> {
        let lacks = if who.is_some() && self.lacks.0 == who { &self.lacks.1[..] } else { &[] };
        with_body(items, &self.lent, &self.own, lacks, catalog::kinds_of)
    }

    /// The kind of each of these pieces, by the game's rules.
    fn kinds_in(&self, items: &[Item]) -> Vec<Option<u32>> {
        let known = |i: &Item| self.lent.iter().chain(&self.own).find(|p| p.0.hash == i.hash).map(|p| p.1);
        let found = catalog::kinds_of(&items.iter().map(|i| i.hash).collect::<Vec<_>>());
        items.iter().zip(found).map(|(i, k)| self.kind_of(*i).or(k).or_else(|| known(i))).collect()
    }

    /// The parts of a body among `items` that the game leaves out by its rules, because something else among
    /// them pushes them off.
    fn covered(&self, items: &[Item]) -> Vec<Item> {
        let is_part = |i: &Item| !self.wardrobe.is_listed(i.hash);
        if !self.knows_rules || !items.iter().any(is_part) {
            return Vec::new();
        }
        let kinds = self.kinds_in(items);
        let all: BTreeSet<u32> = kinds.iter().flatten().copied().collect();
        // One piece is not in its own way.
        let pushed: BTreeSet<u32> = all.iter().flat_map(|k| self.rules.list(*k).into_iter().filter(move |p| p != k)).collect();
        items.iter().zip(&kinds).filter(|(i, k)| is_part(i) && k.is_some_and(|k| pushed.contains(&k))).map(|(i, _)| *i).collect()
    }

    /// Writes to the log all there is to know about parts of a body that don't go on.
    fn log_parts(&self, p: &Ped<'_>, parts: &[Item]) {
        let on: Vec<Item> = fast::having(p, |_| true).into_iter().map(|hash| Item { hash, variant: 0 }).collect();
        let (kinds, wanted) = (self.kinds_in(&on), self.kinds_in(parts));
        let names = |all: &mut dyn Iterator<Item = u32>| all.map(|h| format!("{h:08X}")).collect::<Vec<_>>().join(" ");
        for (part, kind) in parts.iter().zip(wanted) {
            let kind = kind.unwrap_or_default();
            let same = names(&mut on.iter().zip(&kinds).filter(|x| *x.1 == Some(kind)).map(|x| x.0.hash));
            let by: BTreeSet<u32> = kinds.iter().flatten().copied().filter(|k| *k != kind && self.rules.list(*k).contains(&kind)).collect();
            let by = names(&mut by.into_iter());
            let (is_there, has_shape) = (catalog::lists(&[part.hash]), catalog::shape(part.hash, part.variant).is_some());
            let (hash, queue) = (part.hash, fast::queue(p).map(|q| q.len()));
            viper::log!("{hash:08X} of kind {kind:08X} doesn't go on; on of that kind: [{same}], pushed by [{by}], listed: {is_there}, has a shape: {has_shape}, outfits waiting: {queue:?}");
        }
    }

    /// Stops the change on its way, and gives the number of the next one.
    fn next_job(&mut self) -> u64 {
        self.job += 1;
        self.busy = None;
        self.job
    }

    /// Whether a newer change took the place of this one. Trying something on doesn't.
    fn is_old(&self, job: &Job) -> bool {
        job.id != if job.is_for == For::Trial { self.job } else { self.wish }
    }

    /// Whether the list of what the game draws makes sense: only then does it say something.
    fn can_see(&self, g: &Game<'_>, job: &Job) -> bool {
        let drawn = g.ped_from_handle(job.who).filter(|_| self.doubts < DOUBTS).map(|p| fast::drawn(&p)).unwrap_or_default();
        job.old.iter().filter(|i| drawn.contains(&i.hash)).count() >= 3
    }

    /// The game makes a look of so many outfits and no more. It never gets done with one that has a bag of
    /// loot in it, and then all that come after it wait.
    fn make_room(&self, p: &Ped<'_>) {
        if fast::queue(p).is_none_or(|q| q.len() < catalog::QUEUE_MOST) {
            return;
        }
        for h in fast::having(p, |h| self.wardrobe.is_carried(h)) {
            viper::log!("the game has no room for another outfit; taking {h:08X} off");
            let _ = p.take_off(h);
        }
    }

    /// The game doesn't take any clothes. Writes down how things are, and gives what to tell the player.
    fn why_refused(&self, g: &Game<'_>, p: &Ped<'_>, job: &Job) -> &'static str {
        let (on, drawn) = (self.on(g, p, job.who).map_or(0, |on| on.len()), fast::drawn(p).len());
        let (what, n, bones) = (&job.what, job.items.len(), fast::bones());
        viper::log!("{what}: the game refused {n} pieces; {on} on, {drawn} drawn, {bones:?} bones");
        let (bags, holds, queue) = (fast::having(p, |h| self.wardrobe.is_carried(h)), fast::carries(g, job.who), fast::queue(p));
        viper::log!("bags on: {bags:08X?}, something in the hands: {holds}, outfits waiting: {queue:?}");
        if holds || !bags.is_empty() {
            HANDS_FULL
        } else if queue.is_some_and(|q| q.len() >= catalog::QUEUE_MOST) {
            STUCK
        } else {
            REFUSED
        }
    }

    /// What somebody has on, if that can be told right now.
    fn on(&self, g: &Game<'_>, ped: &Ped<'_>, who: ScriptHandle) -> Option<Vec<Item>> {
        self.seen_on(g, ped, who).ok().filter(|items| !items.is_empty())
    }

    fn seen_on(&self, g: &Game<'_>, ped: &Ped<'_>, who: ScriptHandle) -> Result<Vec<Item>> {
        let sent = self.sent.iter().filter(|x| x.who == who);
        let sent = sent.flat_map(|x| x.on.iter().chain(&x.items).chain(x.earlier.iter().rev().flatten()));
        let tried = self.trial.iter().filter(|t| t.who == who).flat_map(|t| t.on.iter().chain(&t.real));
        let dressed = self.dressed.iter().filter(|d| d.0 == who).flat_map(|d| &d.1);
        let lent = self.lent.iter().map(|p| &p.0);
        let mut on = fast::on(g, ped, sent.chain(tried).chain(dressed).chain(lent))?;
        // A second chain or ring the mod did not just put on, as after loading, counts too: else
        // saving the look would leave it out, and putting the kept clothes on would take it off.
        for (hash, variant) in fast::styles_on(ped) {
            let layered = self.wardrobe.find(hash).and_then(|p| p.shelf()).is_some_and(|s| matches!(s, Shelf::Jewelry | Shelf::Tattoos));
            if layered && !on.iter().any(|i| i.hash == hash) {
                on.push(Item { hash, variant });
            }
        }
        // A bag of loot is the game's: it goes on over the clothes and comes off by itself.
        on.retain(|i| !self.wardrobe.is_carried(i.hash));
        Ok(on)
    }

    /// The kind the game's rules go by for clothes, jewelry and tattoos in their style.
    fn kind_of(&self, i: Item) -> Option<u32> {
        let own = self.wardrobe.find(i.hash).filter(|p| self.wardrobe.adds_up(p.hash))?.kind;
        Some(if self.knows_rules { rules::kind_of(i, own) } else { own })
    }

    /// The kinds of what the player has on, and of what is on everybody else the mod dressed. `None` if that can't
    /// be told right now.
    fn kinds_worn(&self, g: &Game<'_>) -> Option<Vec<Vec<u32>>> {
        let me = g.player().ok()?;
        let who = me.entity().handle().ok()?;
        let mine = self.on(g, &me, who)?;
        let others = self.dressed.iter().filter(|d| d.0 != who && g.ped_from_handle(d.0).is_some()).map(|d| &d.1);
        let kinds = |items: &Vec<Item>| items.iter().filter_map(|i| self.kind_of(*i)).collect();
        Some(core::iter::once(&mine).chain(others).map(kinds).collect())
    }

    /// The pieces that the game by itself has only one of at a time, two by two.
    fn rivals(&self, items: &[Item]) -> Vec<(Item, Item)> {
        let of = |i: &Item| {
            let kind = self.kind_of(*i)?;
            // As far as is known, there is one of each kind.
            Some((*i, kind, if self.knows_rules { self.rules.list(kind) } else { Vec::from([kind]) }))
        };
        let all: Vec<(Item, u32, Vec<u32>)> = items.iter().filter_map(of).collect();
        let clash = |a: &(Item, u32, Vec<u32>), b: &(Item, u32, Vec<u32>)| a.2.contains(&b.1) || b.2.contains(&a.1);
        let with_earlier = |(n, b)| all[..n].iter().filter(move |a| clash(a, b)).map(move |a| (a.0, b.0));
        all.iter().enumerate().flat_map(with_earlier).collect()
    }

    /// What of `items` is not on together with `new`, as far as that is known.
    fn apart_from(&self, new: Item, items: &[Item]) -> Vec<Item> {
        let others = items.iter().copied().filter(|i| i.hash != new.hash);
        if !self.adds {
            let rivals = self.rivals(items);
            return others.filter(|i| rivals.contains(&(new, *i)) || rivals.contains(&(*i, new))).collect();
        }
        others.filter(|i| self.apart.contains(&pair(new, *i))).collect()
    }

    /// Why something doesn't stay on with this.
    fn why_apart(&self, stays: Item) -> String {
        let name = self.wardrobe.find(stays.hash).map_or("what you wear", |p| &p.label);
        format!("the game doesn't keep it on together with {name}")
    }

    /// Why something isn't on: another one stays, or the game doesn't show it.
    fn why_off(&self, stays: Option<Item>) -> String {
        stays.map_or(UNSEEN.to_string(), |i| self.why_apart(i))
    }

    /// `worn` with a piece put on, without what doesn't stay on together with it.
    fn with(&self, worn: &[Item], new: &Piece, style: u32, mode: Mode, model: Model, female: Option<bool>) -> Answer<Change> {
        let w = &self.wardrobe;
        let mut change = w.with(worn, new, style, mode, &self.spare(model), female);
        let new = Item { hash: new.hash, variant: style };
        let off = self.apart_from(new, &change.items);
        let items: Vec<Item> = change.items.iter().copied().filter(|i| !off.contains(i)).collect();
        if w.bares(worn, &items) {
            let needed = |i: &&Item| w.bares(worn, &worn.iter().copied().filter(|j| j != *i).collect::<Vec<_>>());
            return Err(self.why_apart(off.iter().find(needed).or(off.first()).copied().unwrap_or(new)));
        }
        change.items = items;
        change.back.retain(|i| !off.contains(i));
        change.apart = off.into_iter().filter(|i| worn.contains(i)).collect();
        change.off.extend(&change.apart);
        Ok(change)
    }

    /// `worn` with `pick`, and what that is called.
    fn plan(&self, worn: &[Item], pick: Pick, mode: Mode, model: Model, female: Option<bool>) -> Answer<(Vec<Item>, String)> {
        let w = &self.wardrobe;
        let gone = || "the game doesn't list this any more".to_string();
        let (items, what) = match pick {
            Pick::Piece(i) => {
                let p = w.find(i.hash).ok_or_else(gone)?;
                (self.with(worn, p, i.variant, mode, model, female)?.items, p.label.clone())
            }
            Pick::Outfit(i) => {
                let o = w.outfits.get(i as usize).ok_or_else(gone)?;
                (w.with_outfit(worn, o), o.label.clone())
            }
            Pick::Ink(who, look) => (w.with_tattoos(worn, who, look).ok_or_else(gone)?, format!("{}'s tattoos", NPCS[usize::from(who)].3)),
            Pick::Saved(n, part) => {
                let o = self.outfits.find(model, n).ok_or("this outfit was deleted")?;
                let is_lead = LEADS.contains(&model.hash());
                let items = match part {
                    // The story may have changed a main character's face since.
                    Part::All => keeper::wanted(w, &o.items, worn, is_lead),
                    Part::Clothes => w.with_clothes(worn, &o.items),
                };
                if !w.is_whole(&items, is_lead) {
                    return Err("there is not enough of a person in these clothes".to_string());
                }
                (items, o.title())
            }
        };
        // Someone who already wears more can still swap things.
        if items.len() > worn.len() {
            if let Some(why) = w.too_many(&items) {
                return Err(why);
            }
            // Otherwise it is counted once the clothes are loaded, or what is too much comes off again.
            let is_safe = self.counts || bones::is_installed();
            if !is_safe && fast::bones().is_some_and(|n| n >= MOST_BONES) {
                return Err(TOO_MUCH.to_string());
            }
        }
        // Also while something is only tried on.
        let items = match female_lead(model) {
            Some(female) => w.with_underwear(items, female),
            None => items,
        };
        Ok((items, what))
    }

    /// The player and what they really wear, counting a change on its way.
    fn current(&self, g: &Game<'_>) -> Result<(ScriptHandle, Vec<Item>)> {
        let me = g.player()?;
        let who = me.entity().handle()?;
        if let Some(j) = self.busy.as_ref().filter(|j| j.who == who && j.is_for != For::Trial) {
            return Ok((who, j.items.clone()));
        }
        if let Some(t) = self.trial.as_ref().filter(|t| t.who == who) {
            return Ok((who, t.real.clone()));
        }
        if let Some(x) = self.sent.as_ref().filter(|x| x.who == who) {
            return Ok((who, x.items.clone()));
        }
        Ok((who, self.seen_on(g, &me, who)?))
    }

    /// What was worn earlier, the best first.
    fn spare(&self, model: Model) -> [&[Item]; 2] {
        [&self.previous, self.before.iter().find(|b| b.0 == model).map_or(&[], |b| &b.1)]
    }

    /// Notes kept pieces that somebody can't have, so that nobody asks for them all the time.
    fn lack(&mut self, who: ScriptHandle, items: impl Iterator<Item = Item>) {
        if self.lacks.0 != Some(who) {
            self.lacks = (Some(who), Vec::new());
        }
        self.lacks.1.extend(items);
    }

    /// What follows once clothes are on for good.
    fn note(&mut self, g: &Game<'_>, job: &Job) {
        if job.is_for == For::Own {
            self.before.retain(|b| b.0 != job.model);
        }
        if job.is_for != For::Kept && self.lacks.0 == Some(job.who) {
            self.lacks.1.retain(|i| !job.items.contains(i));
        }
        self.dressed.retain(|d| d.0 != job.who && g.ped_from_handle(d.0).is_some());
        self.dressed.push((job.who, job.items.clone()));
        if job.is_for != For::Kept {
            self.news = Some((job.model, (job.is_for != For::Own).then(|| job.items.clone())));
        }
    }

    /// Asks for the sets these pieces come with. Returns each with its pieces.
    fn hold_sets(&mut self, items: &[Item]) -> Vec<(Ticket, Vec<u32>)> {
        let mut pieces: BTreeMap<u16, Vec<u32>> = BTreeMap::new();
        for i in items {
            if let Some(s) = self.wardrobe.source_of(i.hash) {
                pieces.entry(s).or_default().push(i.hash);
            }
        }
        let mut out = Vec::new();
        for (s, pieces) in pieces {
            // A request the game let go of never loads, or reads as loaded while its pieces are gone
            // from the list.
            let is_bad = |t: Ticket| sets::is_refused(t) || sets::is_old(t) && !(sets::ready(t) && catalog::lists(&pieces));
            if let Some(h) = self.holds.get(&s).map(|h| h.ticket).filter(|t| is_bad(*t)) {
                viper::log!("clothing set {s} is not in; asking again");
                sets::end(h);
                self.holds.remove(&s);
            }
            self.uses += 1;
            let used = self.uses;
            if let Some(h) = self.holds.get_mut(&s) {
                h.used = used;
                out.push((h.ticket, pieces));
            } else if let Some(ticket) = self.wardrobe.sources.get(usize::from(s)).and_then(|s| sets::start(*s)) {
                self.holds.insert(s, Hold { ticket, used });
                out.push((ticket, pieces));
            }
        }
        out
    }

    /// Whether the game doesn't have a piece, and asking for it wouldn't change that: nobody knows the
    /// set it comes with, the game refuses that set, or it is in without the piece.
    fn is_away(&self, hash: u32) -> bool {
        if catalog::lists(&[hash]) {
            return false;
        }
        let Some(source) = self.wardrobe.source_of(hash) else { return true };
        self.holds.get(&source).is_some_and(|h| sets::is_refused(h.ticket) || sets::ready(h.ticket))
    }

    /// Lets go of the sets nothing needs any more.
    fn drop_sets(&mut self, g: &Game<'_>) {
        // Not known what is worn: keep everything.
        let Some(mut keep) = self.sets_in_use(g) else { return };
        keep.extend(spare(self.holds.iter().filter(|(s, _)| !keep.contains(s)).map(|(s, h)| (h.used, *s)).collect()));
        self.holds.retain(|s, h| {
            let kept = keep.contains(s);
            if !kept {
                sets::stop(h.ticket);
            }
            kept
        });
    }

    /// The sets of all clothes that are on somebody or will be. `None` if that can't be told now.
    fn sets_in_use(&self, g: &Game<'_>) -> Option<BTreeSet<u16>> {
        let (_, worn) = self.current(g).ok()?;
        let tried = self.trial.iter().flat_map(|t| t.real.iter().chain(&t.on));
        let before = self.before.iter().flat_map(|b| b.1.iter());
        let dressed = self.dressed.iter().filter(|d| g.ped_from_handle(d.0).is_some()).flat_map(|d| d.1.iter());
        // A change on its way can be the other main character's: the player may have switched.
        let coming = self.busy.iter().map(|j| &j.items).chain(self.sent.iter().map(|x| &x.items)).flatten();
        let needed = worn.iter().chain(before).chain(dressed).chain(coming).chain(tried);
        Some(needed.filter_map(|i| self.wardrobe.source_of(i.hash)).collect())
    }
}

/// Of `(used, set)`, the sets used last.
fn spare(mut unused: Vec<(u64, u16)>) -> Vec<u16> {
    unused.sort_unstable_by(|a, b| b.cmp(a));
    unused.into_iter().take(SPARE_SETS).map(|s| s.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn the_sets_used_last_stay() {
        let unused: Vec<(u64, u16)> = (0..40u16).map(|i| (u64::from(i), i)).collect();
        let kept = spare(unused);
        assert_eq!(kept.len(), SPARE_SETS);
        assert!(kept.contains(&39) && !kept.contains(&0));
    }

    #[test]
    fn lost_changes_are_told_from_the_games_own() {
        let i = |hash| Item { hash, variant: 1 };
        // A head, a shirt and trousers; a hat (3) was tried on.
        let (own, hat) = (vec![i(0), i(1), i(2)], vec![i(0), i(1), i(2), i(3)]);
        let earlier = [own.clone(), hat.clone()];
        let after = |on: &[Item], want: &[Item], earlier: &[Vec<Item>]| outcome(on, want, earlier, |_, _| false);
        assert_eq!(after(&own, &own, &earlier), Outcome::On);
        assert_eq!(after(&hat, &own, &earlier), Outcome::Behind);
        assert_eq!(after(&own, &hat, core::slice::from_ref(&own)), Outcome::Behind);
        // The game left the shirt out by itself, but the hat is still there.
        assert_eq!(after(&[i(0), i(2), i(3)], &own, &earlier), Outcome::Behind);
        assert_eq!(after(&[i(0), i(2)], &own, &earlier), Outcome::Other);
        // A mission dressed the player.
        assert_eq!(after(&[i(0), i(7), i(8)], &own, &earlier), Outcome::Other);
    }

    #[test]
    fn what_the_game_leaves_out_is_told_from_what_got_lost() {
        let i = |hash| Item { hash, variant: 1 };
        // Hashes from 10 on are necklaces, of which the game keeps one.
        let clash = |a: &Item, b: &Item| a.hash >= 10 && b.hash >= 10;
        let (one, two) = (vec![i(0), i(1), i(10)], vec![i(0), i(1), i(10), i(11)]);
        let earlier = core::slice::from_ref(&one);
        assert_eq!(outcome(&two, &two, earlier, clash), Outcome::On);
        assert_eq!(outcome(&[i(0), i(1), i(11)], &two, earlier, clash), Outcome::LeftOut(vec![(i(10), i(11))]));
        // The same as before, but it is no use to wait for the second one.
        assert_eq!(outcome(&one, &two, earlier, clash), Outcome::LeftOut(vec![(i(11), i(10))]));
        // Not even the shoes (2) are on yet.
        let more = [&two[..], &[i(2)]].concat();
        assert_eq!(outcome(&one, &more, earlier, clash), Outcome::Behind);
        // Neither of them is on: that has another reason.
        assert_eq!(outcome(&[i(0), i(1)], &two, earlier, clash), Outcome::Other);
    }

    #[test]
    fn what_never_shows_is_found() {
        let i = |hash| Item { hash, variant: 1 };
        // A head, a shirt and trousers; hair is from 20 on.
        let own = vec![i(0), i(1), i(2)];
        let earlier = core::slice::from_ref(&own);
        let after = |on: &[Item], want: &[Item]| never_came(on, want, earlier, |h| h < 20);
        // A jacket (3) comes on top, or another shirt (4) takes the place of the first.
        let (jacket, swap) = (vec![i(0), i(1), i(2), i(3)], vec![i(0), i(2), i(4)]);
        assert_eq!((after(&own, &jacket), after(&jacket, &jacket)), (Some(i(3)), None));
        assert_eq!((after(&[i(0), i(2)], &swap), after(&swap, &swap)), (Some(i(4)), None));
        assert_eq!(after(&own, &swap), None, "nothing of the change came");
        // The game chose the style itself, took off what was on before, or put the hair away.
        assert_eq!(after(&[i(0), i(1), i(2), Item { hash: 3, variant: 2 }], &jacket), None);
        assert_eq!(after(&[i(0), i(2)], &own), None);
        assert_eq!(after(&own, &[&own[..], &[i(20)]].concat()), None);
    }

    /// A head (1), the halves of a body (2, 3) and of another one (12, 13), and clothes from 20 on. The kind of a
    /// piece is its last digit.
    fn body(hash: u32) -> (Item, u32) {
        (Item { hash, variant: 1 }, hash % 10)
    }

    #[test]
    fn what_is_borrowed_goes_along_with_every_change() {
        let i = |hash| Item { hash, variant: 1 };
        let kinds = |all: &[u32]| all.iter().map(|h| Some(h % 10)).collect::<Vec<_>>();
        let (own, lent) = ([body(1), body(2), body(3)], [body(12), body(13)]);
        let hashes = |all: Vec<Item>| all.iter().map(|i| i.hash).collect::<Vec<_>>();
        // The halves got lost, or the character's own are on.
        for on in [vec![i(1), i(25), i(26)], vec![i(1), i(2), i(3), i(25), i(26)]] {
            assert_eq!(hashes(with_body(on, &lent, &own, &[], kinds)), [1, 25, 26, 12, 13]);
        }
        // Nothing is wrong: nothing changes, not even the order.
        let fine = vec![i(12), i(1), i(13), i(25)];
        assert_eq!(with_body(fine.clone(), &lent, &own, &[], |_| unreachable!()), fine);
        // A half that doesn't go on leaves the character's own in place, or gets it back.
        let without = |on: Vec<Item>, lacks: &[Item]| hashes(with_body(on, &lent, &own, lacks, kinds));
        assert_eq!(without(vec![i(1), i(2), i(13), i(25)], &[i(12)]), [1, 2, 13, 25]);
        assert_eq!(without(vec![i(1), i(13), i(25)], &[i(12)]), [1, 13, 25, 2]);
        assert_eq!(without(vec![i(1), i(13), i(25)], &[i(12), i(2)]), [1, 13, 25], "neither of them goes on");
        // With nothing borrowed, nobody goes without legs.
        assert_eq!(hashes(with_body(vec![i(1), i(2), i(25)], &[], &own, &[], kinds)), [1, 2, 25, 3]);
        // It isn't known what this is.
        assert_eq!(hashes(with_body(vec![i(25)], &[], &own, &[], |all| all.iter().map(|_| None).collect())), [25]);
    }

    #[test]
    fn a_lost_part_of_somebody_else_is_told_from_one_of_the_own() {
        let i = |hash| Item { hash, variant: 1 };
        let lent = [(i(1), guise::NEEDED[0]), (i(2), 0)];
        assert!(is_borrowed(&[i(9), i(1)], &lent));
        assert!(!is_borrowed(&[i(9), i(2)], &lent), "one can do without it");
        assert!(!is_borrowed(&[i(9)], &lent) && !is_borrowed(&[i(1)], &[]));
    }

    #[test]
    fn a_body_that_lacks_a_part_is_not_dressed_again_and_again() {
        let i = |hash| Item { hash, variant: 1 };
        let want = vec![i(1), i(12), i(13), i(25)];
        let is_choice = |h: u32| h >= 20;
        assert_eq!(only_parts(&[i(1), i(25)], &want, is_choice), Some(vec![i(12), i(13)]));
        assert_eq!(only_parts(&want, &want, is_choice), None, "all of it is on");
        assert_eq!(only_parts(&[i(1), i(12), i(13)], &want, is_choice), None, "clothes are missing");
        assert_eq!(only_parts(&[i(1), i(25), i(26)], &want, is_choice), None, "something else is still on");
        // The game picked the style by itself.
        let other = Item { hash: 12, variant: 9 };
        assert_eq!(as_they_are(want.clone(), &[i(1), other], is_choice), [i(1), other, i(13), i(25)]);
        assert_eq!(as_they_are(want.clone(), &[Item { hash: 25, variant: 9 }], is_choice), want, "clothes are a choice");
    }

    #[test]
    fn a_change_the_game_refuses_leaves_everything_as_it_is() {
        let i = |hash| Item { hash, variant: 1 };
        let is_body = |h| h < 10;
        // 1 is hair, 10 and 11 are clothes.
        let old = [i(1), i(10)];
        assert_eq!(refusal(&old, &old, &[i(1), i(11)], &[i(1), i(11)], is_body), None);
        assert!(refusal(&old, &old, &[i(1), i(11)], &[i(1)], is_body).is_some());
        assert!(refusal(&old, &old, &[i(1), i(11)], &[i(11)], is_body).is_some());
        // An outfit of which one piece doesn't fit, and taking something off.
        assert_eq!(refusal(&old, &old, &[i(1), i(11), i(12)], &[i(1), i(11)], is_body), None);
        assert_eq!(refusal(&old, &old, &[i(1)], &[i(1)], is_body), None);
        // Somebody bare gets a body with their clothes.
        assert!(refusal(&[i(1), i(11)], &[], &[i(1), i(11)], &[i(11)], is_body).is_some());
    }

    #[test]
    fn hair_gives_way_to_the_barber_but_not_to_the_characters_own() {
        use crate::wardrobe::tests::{from_index, small, HAIR, HAIR2};
        let w = from_index();
        let first = |page: &str, n: usize| Item { hash: w.pieces.iter().filter(|p| p.page() == page).nth(n).unwrap().hash, variant: 0 };
        let (mine, own, beard, hat) = (first("Hairstyles", 0), first("Hairstyles", 1), first("Beards", 0), first("Hats", 0));
        let look = [hat, mine, beard];
        assert_eq!(lost_hair(w, &[mine, beard], &look, &[own]), []);
        assert_eq!(lost_hair(w, &[own, beard], &look, &[own]), [mine], "the character's own is on instead");
        assert_eq!(lost_hair(w, &[], &look, &[own]), [mine, beard], "nothing is");
        assert_eq!(lost_hair(w, &[hat], &look, &[own]), [], "it is under a hat");
        assert_eq!(lost_hair(w, &[hat, own], &look, &[own]), [mine], "the wrong one is");
        let (w, [mine, barbers]) = (small(), [HAIR, HAIR2].map(|hash| Item { hash, variant: 0 }));
        assert_eq!(lost_hair(&w, &[barbers], &[mine], &[barbers]), [mine]);
        assert_eq!(lost_hair(&w, &[barbers], &[mine], &[]), [], "somebody chose another one");
    }

    #[test]
    fn what_is_not_drawn_any_more_is_found() {
        let on: Vec<Item> = (1..=5).map(|hash| Item { hash, variant: 0 }).collect();
        let mut s = Seen::default();
        assert_eq!(s.gone(&on, &[1, 2, 3, 4]), [], "5 never was");
        assert_eq!(s.gone(&on, &[1, 2, 3]), [4]);
        assert_eq!(s.gone(&on, &[1]), [], "the whole character is out of the picture");
        assert_eq!(s.gone(&on, &[1, 2, 3, 5]), [4]);
        assert_eq!(s.gone(&on[1..], &[2, 3, 5]), [], "under something else now, perhaps");
    }

    #[test]
    fn problems_read_as_sentences() {
        assert_eq!(reason(Error::Refused("nothing was changed")), "nothing was changed");
        assert!(reason(Error::EntityGone).starts_with("your character"));
    }
}
